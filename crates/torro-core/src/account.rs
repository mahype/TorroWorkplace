//! Accounts the suite signs in to.
//!
//! An account is set up once and serves every app. Where and as whom lives in
//! `accounts.json` in the core's config directory; the secret (for Nextcloud the app
//! password from Login Flow v2, for GitHub the token, for a CalDAV account of a mail provider its
//! password or app password, for a mail account the password of its IMAP and SMTP servers) lives in
//! the system keychain: Secret Service on Linux, Keychain on macOS, Credential Manager on Windows.
//! On macOS all of them share one entry, and every process reads the keychain once ([`vault`]).
//! A mail account keeps its servers and settings next to it in `accounts.json` (types from
//! `torro-mail`, task M2.1).
//!
//! An AI account (task KI.1a, [`AccountKind::Ai`]) keeps the base address of its server in
//! `server` and which kind of server it is in [`Account::ai`]; its API key, if it has one, lives in
//! the keychain like every secret.
//!
//! An ntfy account (task E5.12, [`AccountKind::Ntfy`]) keeps its server's base address in `server`
//! and the topics it subscribes to with their labels in [`Account::ntfy`]; the login's secret (a
//! password or an access token `tk_…`), if it has one, lives in the keychain like every secret.
//!
//! A secret on its way there travels as a [`Secret`], which never shows its value in `Debug`.

use std::borrow::Cow;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use torro_mail::{InvalidAddress, MailAccountConfig, MailSettings, Security};

use crate::AppId;
use crate::ai::AiProvider;
use crate::paths::AppPaths;
use crate::settings::SearchProviderId;

pub mod vault;

/// The account secrets of this process ([`vault`]): bundled in one keychain entry on macOS, one
/// entry per account elsewhere; read once per process either way. Filed under the keychain service
/// of this core: a second core for tests has one of its own ([`crate::instance`], issue #877).
static SECRETS: LazyLock<Mutex<vault::Vault<vault::SystemKeychain>>> = LazyLock::new(|| {
    let keychain = vault::SystemKeychain { service: crate::instance::keychain_service() };
    Mutex::new(vault::Vault::new(keychain, cfg!(target_os = "macos")))
});

/// Runs `f` on [`SECRETS`]; a keychain error becomes [`AccountError::Keychain`].
fn with_secrets<T>(
    f: impl FnOnce(&mut vault::Vault<vault::SystemKeychain>) -> Result<T, String>,
) -> Result<T, AccountError> {
    let mut secrets = SECRETS.lock().unwrap_or_else(PoisonError::into_inner);
    f(&mut secrets).map_err(AccountError::Keychain)
}

/// The file name of the account list in the core's config directory.
pub const ACCOUNTS_FILE: &str = "accounts.json";

/// The keychain entries of client keys start with this (`client-<id>`, kept by the core next to
/// the account secrets). No account id may start with it, or an account could overwrite, read out
/// or delete a client's key.
pub const RESERVED_ID_PREFIX: &str = "client-";

/// The keychain entries of the web search providers' keys start with this (`websearch-<id>`, issue
/// #305, [`search_key`]). No account id may start with it, or an account could overwrite, read out or
/// delete a provider's key.
pub const SEARCH_KEY_PREFIX: &str = "websearch-";

/// `id` is reserved for client keys ([`RESERVED_ID_PREFIX`]), the keys of web search providers
/// ([`SEARCH_KEY_PREFIX`]) or the keychain vault ([`vault::VAULT_ENTRY`]) and never names an account.
pub fn is_reserved_id(id: &str) -> bool {
    id.starts_with(RESERVED_ID_PREFIX) || id.starts_with(SEARCH_KEY_PREFIX) || id == vault::VAULT_ENTRY
}

/// The keychain entry of the key of `provider`: `websearch-<id>` (`websearch-brave`).
pub fn search_key_entry(provider: SearchProviderId) -> String {
    format!("{SEARCH_KEY_PREFIX}{}", provider.name())
}

/// The stored key of the web search provider `provider` (issue #305), `None` when there is none. Kept
/// with the account secrets ([`vault`], bundled on macOS), under [`search_key_entry`]. Blocks on the
/// keychain: call it off the threads that serve requests.
pub fn search_key(provider: SearchProviderId) -> Result<Option<String>, AccountError> {
    with_secrets(|secrets| secrets.get(&search_key_entry(provider)))
}

/// Stores `key` as the key of `provider` ([`search_key`]), replacing what was there.
pub fn set_search_key(provider: SearchProviderId, key: &str) -> Result<(), AccountError> {
    with_secrets(|secrets| secrets.set(&search_key_entry(provider), key))
}

/// Removes the key of `provider` ([`search_key`]); a missing one is fine.
pub fn delete_search_key(provider: SearchProviderId) -> Result<(), AccountError> {
    with_secrets(|secrets| secrets.delete(&search_key_entry(provider)))
}

/// What kind of server an account talks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// Nextcloud: CalDAV for calendars and tasks, more to come.
    Nextcloud,
    /// GitHub: issues and pull requests (task G.1). Written `github`.
    #[serde(rename = "github")]
    GitHub,
    /// Any other CalDAV server, usually the calendars and tasks of a mail provider (mailbox.org,
    /// Posteo, Fastmail, iCloud …; task M7.1), signed in to with a password or app password.
    /// Written `caldav`.
    #[serde(rename = "caldav")]
    CalDav,
    /// A mail account (task M2.1): IMAP and SMTP, and on request the calendars and tasks of the
    /// same sign-in over CalDAV. Its servers are in [`Account::mail`], what the person set for it
    /// in [`Account::mail_settings`]. Written `mail`.
    Mail,
    /// An AI account (task KI.1a, `docs/ki.md`): a server the suite asks a model, local (Ollama,
    /// LM Studio) or in the cloud (OpenRouter). Its base address is `server`, its kind of server
    /// [`Account::ai`]. It has no calendars, task lists or mail. Written `ai`.
    Ai,
    /// An ntfy account (task E5.12, `docs/eingang.md`): a server whose topics the inbox
    /// subscribes to. Its base address is `server`, its topics and user name [`Account::ntfy`];
    /// the secret of its login, if any, is in the keychain. No calendars, task lists or mail.
    /// Written `ntfy`.
    Ntfy,
}

impl AccountKind {
    /// How the kind is written in `accounts.json` and in the API (`AccountInfo::kind`):
    /// `nextcloud`, `github`, `caldav`, `mail`, `ai`, `ntfy`.
    pub fn name(self) -> &'static str {
        match self {
            AccountKind::Nextcloud => "nextcloud",
            AccountKind::GitHub => "github",
            AccountKind::CalDav => "caldav",
            AccountKind::Mail => "mail",
            AccountKind::Ai => "ai",
            AccountKind::Ntfy => "ntfy",
        }
    }
}

/// Where GitHub accounts live: the `server` of every [`Account::github`].
pub const GITHUB_SERVER: &str = "https://github.com";

/// A secret on its way to the keychain or to its server: a password, an app password, a token.
///
/// `Debug` shows `Secret(…)`, never the value, so a secret cannot slip into a log, an error
/// message or an answer by accident. It serializes as the plain string (a request has to carry
/// it), and its JSON Schema is a `string` marked `writeOnly`. Comparing looks at every byte,
/// whatever differs first. Meant for every secret a request carries: GitHub tokens since G.1, the
/// CalDAV password since M7.1, also inside the CalDAV client's connection data.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(secret: impl Into<String>) -> Secret {
        Secret(secret.into())
    }

    /// The secret itself, to store it or to send it to its server. Never print it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Nothing but white space, so nothing to store.
    pub fn is_blank(&self) -> bool {
        self.0.trim().is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Secret) -> bool {
        let (a, b) = (self.0.as_bytes(), other.0.as_bytes());
        let difference = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
        a.len() == b.len() && difference == 0
    }
}

impl Eq for Secret {}

impl JsonSchema for Secret {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Secret".into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        let mut schema = Schema::default();
        schema.insert("type".into(), "string".into());
        // Clients send it; the core never sends it back.
        schema.insert("writeOnly".into(), true.into());
        schema
    }
}

/// One account, without its secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Stable id, also the keychain entry name, e.g. `nextcloud:anna@cloud.example.org`.
    pub id: String,
    pub kind: AccountKind,
    /// Base URL of the server, e.g. `https://cloud.example.org`.
    pub server: String,
    /// The name the server knows the user by (Nextcloud: `loginName`).
    pub login_name: String,
    /// What to call the account besides its login: for a CalDAV account the provider or the
    /// domain it was found at (`mailbox.org`, `iCloud`). `None` for the other kinds, and in
    /// lists written before task M7.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Where a mail account's servers are ([`AccountKind::Mail`], task M2.1); `None` for the other
    /// kinds and in lists written before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<MailAccountConfig>,
    /// What the person set for a mail account (signature, notifications, services); `None` for the
    /// other kinds and in lists written before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_settings: Option<MailSettings>,
    /// Which kind of server an AI account talks to ([`AccountKind::Ai`], task KI.1a); `None` for
    /// the other kinds and in lists written before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiProvider>,
    /// Named local program (issue #527); transport and account ids remain unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_program: Option<String>,
    /// The topics and the user name of an ntfy account ([`AccountKind::Ntfy`], task E5.12);
    /// `None` for the other kinds and in lists written before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ntfy: Option<NtfyConfig>,
}

/// What an ntfy account keeps besides its server (task E5.12): the topics it subscribes to and
/// the user name of its login. The secret of the login is not part of it: it is in the keychain
/// under the account id ([`Account::set_secret`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtfyConfig {
    /// The topics, in the order the person added them; each name at most once.
    #[serde(default)]
    pub topics: Vec<NtfyTopic>,
    /// The user name of a login with a password; `None` for no login or a login with an access
    /// token (`tk_…`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

/// One topic of an ntfy account (task E5.12): its name on the server and what the person calls it.
///
/// On a public server whoever knows a topic's name can read it, so the name is handled like a
/// password (open question 10 of E5): `Debug` shows only the label, the name goes to the app key
/// alone (agents and the inbox's trait `topic` see the label) and never into a log.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NtfyTopic {
    /// The topic's name on the server: 1 to 64 of `A-Z a-z 0-9 _ -`.
    pub topic: String,
    /// What the person calls the topic (`Backups`), shown in the inbox instead of the name: a
    /// single line of at most 60 characters, not empty.
    pub label: String,
}

impl fmt::Debug for NtfyTopic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NtfyTopic").field("topic", &"…").field("label", &self.label).finish()
    }
}

impl Account {
    pub fn nextcloud(server: &str, login_name: &str) -> Account {
        let host = server.split("://").nth(1).unwrap_or(server).trim_end_matches('/');
        Account {
            id: format!("nextcloud:{login_name}@{host}"),
            kind: AccountKind::Nextcloud,
            server: server.trim_end_matches('/').to_string(),
            login_name: login_name.to_string(),
            display_name: None,
            mail: None,
            mail_settings: None,
            ai: None,
            ai_program: None,
            ntfy: None,
        }
    }

    /// The mail account of `config.address` (task M2.1), signed in to as `login_name`:
    ///
    /// - id `mail:<address>` ([`torro_mail::account_id`]): an address with `/`, white space or
    ///   control characters is refused ([`InvalidAddress`]), so the id never holds a `/` and never
    ///   names a client key's keychain entry;
    /// - `server` the IMAP server as `imaps://<host>:<port>` (TLS) or `imap://<host>:<port>`
    ///   (STARTTLS), for showing; the servers themselves are in `mail`;
    /// - `display_name` the provider or the domain (`mailbox.org`);
    /// - `mail` the config as given, `mail_settings` the given settings.
    ///
    /// The password is not part of it: it goes to the keychain under the id ([`Account::set_secret`]).
    pub fn mail(
        config: MailAccountConfig,
        login_name: &str,
        display_name: &str,
        settings: MailSettings,
    ) -> Result<Account, InvalidAddress> {
        let id = torro_mail::account_id(&config.address)?;
        let scheme = match config.imap.security {
            Security::Tls => "imaps",
            Security::StartTls => "imap",
        };
        Ok(Account {
            id,
            kind: AccountKind::Mail,
            server: format!("{scheme}://{}:{}", config.imap.host, config.imap.port),
            login_name: login_name.to_string(),
            display_name: Some(display_name.to_string()),
            mail: Some(config),
            mail_settings: Some(settings),
            ai: None,
            ai_program: None,
            ntfy: None,
        })
    }

    /// The CalDAV account of `login_name` at the DAV address `server` (task M7.1): id
    /// `caldav:<login>@<host>`, where `<host>` is the host of `server`, with its port when that is
    /// not the scheme's own (`caldav:anna@mailbox.org@dav.mailbox.org`). `server` is kept as
    /// given: it is the address the CalDAV client starts at. `display_name` names the provider.
    ///
    /// The caller checks `login_name`: not empty and without `/`, because collection ids are
    /// split at the first `/` after the account id. The id starts with `caldav:`, so it never
    /// names a client key's keychain entry ([`RESERVED_ID_PREFIX`]).
    pub fn caldav(server: &str, login_name: &str, display_name: &str) -> Account {
        Account {
            id: format!("caldav:{login_name}@{}", authority(server)),
            kind: AccountKind::CalDav,
            server: server.to_string(),
            login_name: login_name.to_string(),
            display_name: Some(display_name.to_string()),
            mail: None,
            mail_settings: None,
            ai: None,
            ai_program: None,
            ntfy: None,
        }
    }

    /// The GitHub account of `login` (task G.1): id `github:<login>`, server [`GITHUB_SERVER`].
    /// The caller checks `login` (GitHub's own answer to the token); it never holds a `/`.
    pub fn github(login: &str) -> Account {
        Account {
            id: format!("github:{login}"),
            kind: AccountKind::GitHub,
            server: GITHUB_SERVER.to_string(),
            login_name: login.to_string(),
            display_name: None,
            mail: None,
            mail_settings: None,
            ai: None,
            ai_program: None,
            ntfy: None,
        }
    }

    /// The AI account of `provider` at the base address `server` (task KI.1a), as
    /// `torro_core::ai::normalize_base` writes it: id `ai:<provider id>@<host>`, where `<host>` is
    /// the host of `server` with its port when that is not the scheme's own
    /// (`ai:ollama@localhost:11434`, `ai:openrouter@openrouter.ai`); `server` as given; no login
    /// name. Connecting the same provider at the same host again replaces the account and its key.
    ///
    /// The id starts with `ai:`, so it never names a client key's keychain entry
    /// ([`RESERVED_ID_PREFIX`]) and never holds a `/` ([`authority`] drops the path).
    pub fn ai(provider: AiProvider, server: &str) -> Account {
        Account {
            id: format!("ai:{}@{}", provider.id(), authority(server)),
            kind: AccountKind::Ai,
            server: server.to_string(),
            login_name: String::new(),
            display_name: None,
            mail: None,
            mail_settings: None,
            ai: Some(provider),
            ai_program: None,
            ntfy: None,
        }
    }

    /// The ntfy account at the base address `server` (task E5.12), as `torro_ntfy::Server` writes
    /// it (`https://ntfy.sh`, `http://localhost:8080`): id `ntfy:<host>`, where `<host>` is the
    /// host of `server` with its port when that is not the scheme's own (`ntfy:ntfy.sh`,
    /// `ntfy:localhost:8080`), so it equals the key of its inbox source
    /// (`torro_inbox::SourceRef::ntfy`); `server` as given; `user` the user name of a login with a
    /// password (also the login name shown), none for no login or an access token. No topics yet:
    /// the caller adds them to [`Account::ntfy`].
    ///
    /// The id starts with `ntfy:`, so it never names a client key's keychain entry
    /// ([`RESERVED_ID_PREFIX`]) and never holds a `/` ([`authority`] drops the path).
    pub fn ntfy(server: &str, user: Option<&str>) -> Account {
        let user = user.map(str::trim).filter(|user| !user.is_empty()).map(str::to_string);
        Account {
            id: format!("ntfy:{}", authority(server)),
            kind: AccountKind::Ntfy,
            server: server.to_string(),
            login_name: user.clone().unwrap_or_default(),
            display_name: None,
            mail: None,
            mail_settings: None,
            ai: None,
            ai_program: None,
            ntfy: Some(NtfyConfig { topics: Vec::new(), user }),
        }
    }

    /// The secret from the keychain, `None` when there is none. Read once per process
    /// ([`vault`]), so the keychain asks at most once.
    pub fn secret(&self) -> Result<Option<String>, AccountError> {
        self.check_id()?;
        with_secrets(|secrets| secrets.get(&self.id))
    }

    /// [`Account::secret`] without a keychain prompt (issue #1030, [`vault::Vault::get_quietly`]):
    /// for reading a password again in the background. Fails where the keychain would ask (on
    /// macOS); on Linux and Windows the same as [`Account::secret`].
    pub fn secret_quietly(&self) -> Result<Option<String>, AccountError> {
        self.check_id()?;
        with_secrets(|secrets| secrets.get_quietly(&self.id))
    }

    pub fn set_secret(&self, secret: &str) -> Result<(), AccountError> {
        self.check_id()?;
        with_secrets(|secrets| secrets.set(&self.id, secret))
    }

    pub fn delete_secret(&self) -> Result<(), AccountError> {
        self.check_id()?;
        with_secrets(|secrets| secrets.delete(&self.id))
    }

    /// The account's id may hold a secret: never that of a client key or the vault
    /// ([`is_reserved_id`]).
    fn check_id(&self) -> Result<(), AccountError> {
        match is_reserved_id(&self.id) {
            true => Err(AccountError::ReservedId(self.id.clone())),
            false => Ok(()),
        }
    }
}

/// `https://dav.example.org:8443/dav/` → `dav.example.org:8443`: host and port of a URL, without
/// scheme, user, path or the scheme's own port, lowercased.
fn authority(server: &str) -> String {
    let rest = server.split_once("://").map_or(server, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let own_port = if server.starts_with("http://") { ":80" } else { ":443" };
    authority.strip_suffix(own_port).unwrap_or(authority).to_ascii_lowercase()
}

/// Why reading or writing accounts failed.
#[derive(Debug)]
pub enum AccountError {
    /// No home directory, so no config directory.
    NoHome,
    Io(io::Error),
    /// `accounts.json` is not what we wrote.
    Format(serde_json::Error),
    /// The system keychain refused or is not running.
    Keychain(String),
    /// The account id starts with [`RESERVED_ID_PREFIX`], which belongs to client keys; such an
    /// account gets no keychain entry.
    ReservedId(String),
}

impl fmt::Display for AccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountError::NoHome => f.write_str("no home directory"),
            AccountError::Io(err) => write!(f, "accounts file: {err}"),
            AccountError::Format(err) => write!(f, "accounts file is damaged: {err}"),
            AccountError::Keychain(err) => write!(f, "keychain: {err}"),
            AccountError::ReservedId(id) => write!(f, "account id {id:?} is reserved for the keychain"),
        }
    }
}

impl std::error::Error for AccountError {}

/// All accounts; an empty list when none are set up yet.
pub fn load() -> Result<Vec<Account>, AccountError> {
    load_from(&accounts_file()?)
}

/// All accounts in the account list at `path` (an [`ACCOUNTS_FILE`]); an empty list when the
/// file does not exist. For callers that are handed their config directory, such as the core's
/// tests, which must never read the user's file.
///
/// An account whose id is reserved for client keys ([`is_reserved_id`]) is left out (and named
/// on stderr): the core never writes one, so it was put there by hand or by another program.
pub fn load_from(path: &Path) -> Result<Vec<Account>, AccountError> {
    let mut accounts: Vec<Account> = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(AccountError::Format)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(AccountError::Io(err)),
    };
    accounts.retain(|account| {
        let reserved = is_reserved_id(&account.id);
        if reserved {
            eprintln!(
                "torro: ignoring account {:?} in {}: the id is reserved for client keys",
                account.id,
                path.display()
            );
        }
        !reserved
    });
    Ok(accounts)
}

/// Replaces the stored accounts. Secrets are not touched.
pub fn save(accounts: &[Account]) -> Result<(), AccountError> {
    save_to(&accounts_file()?, accounts)
}

/// Replaces the account list at `path` (an [`ACCOUNTS_FILE`]) atomically; secrets are not
/// touched. For callers that are handed their config directory, like [`load_from`].
pub fn save_to(path: &Path, accounts: &[Account]) -> Result<(), AccountError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(AccountError::Io)?;
    }
    let json = serde_json::to_vec_pretty(accounts).map_err(AccountError::Format)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(AccountError::Io)?;
    fs::rename(&tmp, path).map_err(AccountError::Io)
}

/// Where this user's account list lives: [`ACCOUNTS_FILE`] in the core's config directory.
pub fn accounts_file() -> Result<PathBuf, AccountError> {
    AppPaths::for_app(AppId::WORKPLACE).map(|p| p.config.join(ACCOUNTS_FILE)).ok_or(AccountError::NoHome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nextcloud_id_names_user_and_host() {
        let account = Account::nextcloud("https://cloud.example.org/", "anna");
        assert_eq!(account.id, "nextcloud:anna@cloud.example.org");
        assert_eq!(account.server, "https://cloud.example.org");
    }

    #[test]
    fn caldav_ids_name_login_and_host_and_keep_the_server() {
        let account = Account::caldav("https://dav.mailbox.org/", "anna@mailbox.org", "mailbox.org");
        assert_eq!(account.id, "caldav:anna@mailbox.org@dav.mailbox.org");
        assert_eq!(account.server, "https://dav.mailbox.org/");
        assert_eq!((account.kind, account.display_name.as_deref()), (AccountKind::CalDav, Some("mailbox.org")));
        assert_eq!(Account::caldav("https://Posteo.de:8443/", "anna", "Posteo").id, "caldav:anna@posteo.de:8443");
        assert_eq!(Account::caldav("https://dav.example.org:443/x/", "anna", "x").id, "caldav:anna@dav.example.org");
        assert_eq!(Account::caldav("http://127.0.0.1:5232/", "anna", "x").id, "caldav:anna@127.0.0.1:5232");
        assert!(!is_reserved_id(&Account::caldav("https://client-x.example.org/", "client-1", "x").id));

        let json = serde_json::to_value(&account).expect("json");
        assert_eq!((json["kind"].as_str(), json["display_name"].as_str()), (Some("caldav"), Some("mailbox.org")));
        assert_eq!(serde_json::from_value::<Account>(json).expect("read back"), account);
        assert_eq!(AccountKind::CalDav.name(), "caldav");
        assert_eq!(AccountKind::Nextcloud.name(), "nextcloud");
    }

    #[test]
    fn lists_from_before_display_names_read_as_before() {
        let json = r#"[{"id":"nextcloud:anna@cloud","kind":"nextcloud","server":"https://cloud","login_name":"anna"}]"#;
        let accounts: Vec<Account> = serde_json::from_str(json).expect("an older list");
        assert_eq!(accounts[0].display_name, None);
        assert_eq!((&accounts[0].mail, &accounts[0].mail_settings), (&None, &None));
        let written = serde_json::to_string(&accounts).expect("json");
        assert!(!written.contains("display_name") && !written.contains("mail"), "{written}");
    }

    fn mailbox_org() -> MailAccountConfig {
        use torro_mail::Endpoint;
        MailAccountConfig {
            address: "Anna@Mailbox.org".into(),
            sender_name: "Anna".into(),
            imap: Endpoint { host: "imap.mailbox.org".into(), port: 993, security: Security::Tls },
            smtp: Endpoint { host: "smtp.mailbox.org".into(), port: 587, security: Security::StartTls },
            caldav: Some("https://dav.mailbox.org/".into()),
            trusted_certificates: Vec::new(),
        }
    }

    #[test]
    fn mail_accounts_are_named_after_the_address_and_keep_config_and_settings() {
        let settings = MailSettings { signature: Some("-- \nAnna".into()), ..MailSettings::default() };
        let account = Account::mail(mailbox_org(), "anna@mailbox.org", "mailbox.org", settings.clone()).expect("valid");
        assert_eq!(account.id, "mail:Anna@mailbox.org");
        assert_eq!((account.kind, account.server.as_str()), (AccountKind::Mail, "imaps://imap.mailbox.org:993"));
        assert_eq!(account.mail_settings.as_ref(), Some(&settings));
        assert!(!is_reserved_id(&account.id));
        let json = serde_json::to_value(&account).expect("json");
        assert_eq!((json["kind"].as_str(), json["mail"]["imap"]["port"].as_u64()), (Some("mail"), Some(993)));
        assert_eq!(serde_json::from_value::<Account>(json).expect("read back"), account);
        assert_eq!(AccountKind::Mail.name(), "mail");

        let starttls = MailAccountConfig {
            imap: torro_mail::Endpoint { host: "mail.example.org".into(), port: 143, security: Security::StartTls },
            ..mailbox_org()
        };
        let account = Account::mail(starttls, "anna", "example.org", MailSettings::default()).expect("valid");
        assert_eq!(account.server, "imap://mail.example.org:143");
    }

    #[test]
    fn mail_accounts_refuse_addresses_with_a_slash() {
        for address in ["anna/x@mailbox.org", "anna@mailbox.org/", "client-1", "anna\u{0}@mailbox.org"] {
            let config = MailAccountConfig { address: address.into(), ..mailbox_org() };
            assert!(Account::mail(config, "anna", "x", MailSettings::default()).is_err(), "{address:?}");
        }
    }

    #[test]
    fn ai_accounts_are_named_after_provider_and_host_and_keep_the_provider() {
        let account = Account::ai(AiProvider::Ollama, "http://localhost:11434/v1");
        assert_eq!(account.id, "ai:ollama@localhost:11434");
        assert_eq!((account.kind, account.ai), (AccountKind::Ai, Some(AiProvider::Ollama)));
        assert_eq!(account.server, "http://localhost:11434/v1");
        let openrouter = Account::ai(AiProvider::OpenRouter, "https://openrouter.ai/api/v1");
        assert_eq!(openrouter.id, "ai:openrouter@openrouter.ai");
        assert!(!openrouter.id.contains('/') && !is_reserved_id(&openrouter.id));
        let json = serde_json::to_value(&openrouter).expect("json");
        assert_eq!((json["kind"].as_str(), json["ai"].as_str()), (Some("ai"), Some("openrouter")));
        assert_eq!(serde_json::from_value::<Account>(json).expect("read back"), openrouter);
        assert_eq!(AccountKind::Ai.name(), "ai");
        // Lists of other kinds do not grow an `ai` field.
        let written = serde_json::to_string(&Account::github("anna")).expect("json");
        assert!(!written.contains("\"ai\""), "{written}");
    }

    #[test]
    fn ntfy_accounts_are_named_after_the_host_and_keep_topics_and_user() {
        let account = Account::ntfy("https://ntfy.sh", None);
        assert_eq!(
            (account.id.as_str(), account.kind, account.login_name.as_str()),
            ("ntfy:ntfy.sh", AccountKind::Ntfy, "")
        );
        assert_eq!(Account::ntfy("http://localhost:8080", Some(" anna ")).id, "ntfy:localhost:8080");
        assert_eq!(Account::ntfy("https://push.example.org:443", None).id, "ntfy:push.example.org");
        let mut anna = Account::ntfy("https://push.example.org", Some("anna"));
        assert_eq!(anna.login_name, "anna");
        let config = anna.ntfy.as_mut().expect("an ntfy account has its config");
        assert_eq!(config.user.as_deref(), Some("anna"));
        config.topics.push(NtfyTopic { topic: "secret_backups".into(), label: "Backups".into() });
        assert!(!is_reserved_id(&anna.id) && !anna.id.contains('/'));

        let json = serde_json::to_value(&anna).expect("json");
        assert_eq!(json["kind"], "ntfy");
        assert_eq!(json["ntfy"]["topics"][0]["topic"], "secret_backups", "the list keeps the name");
        assert_eq!(serde_json::from_value::<Account>(json).expect("read back"), anna);
        assert_eq!(AccountKind::Ntfy.name(), "ntfy");
        // The name is a password on a public server: no `Debug` shows it.
        let shown = format!("{anna:?}");
        assert!(!shown.contains("secret_backups") && shown.contains("Backups"), "{shown}");
        // Lists of other kinds do not grow an `ntfy` field.
        let written = serde_json::to_string(&Account::github("anna")).expect("json");
        assert!(!written.contains("ntfy"), "{written}");
    }

    #[test]
    fn a_missing_list_is_empty_and_a_written_one_is_read() {
        // A file of our own in the system's temp directory; never the user's list.
        let path = std::env::temp_dir().join(format!("torro-core-{}-{ACCOUNTS_FILE}", std::process::id()));
        let _ = fs::remove_file(&path);
        assert!(load_from(&path).expect("no file is no accounts").is_empty());
        let accounts = vec![Account::nextcloud("https://cloud.example.org", "anna")];
        fs::write(&path, serde_json::to_vec(&accounts).expect("json")).expect("written");
        let read = load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(read.expect("read"), accounts);
    }

    #[test]
    fn github_accounts_are_named_after_the_login_and_written_github() {
        let account = Account::github("mahype");
        assert_eq!((account.id.as_str(), account.server.as_str()), ("github:mahype", GITHUB_SERVER));
        assert_eq!(account.kind, AccountKind::GitHub);
        let json = serde_json::to_value(&account).expect("json");
        assert_eq!(json["kind"], "github");
        assert_eq!(serde_json::from_value::<Account>(json).expect("read back"), account);
    }

    #[test]
    fn a_list_is_saved_to_the_given_file_and_read_back() {
        // A directory of our own in the system's temp directory; never the user's list.
        let dir = std::env::temp_dir().join(format!("torro-core-save-{}", std::process::id()));
        let path = dir.join("config").join(ACCOUNTS_FILE);
        let accounts = vec![Account::nextcloud("https://cloud.example.org", "anna"), Account::github("anna")];
        let saved = save_to(&path, &accounts);
        let read = load_from(&path);
        let _ = fs::remove_dir_all(&dir);
        saved.expect("saved");
        assert_eq!(read.expect("read"), accounts);
    }

    #[test]
    fn account_ids_of_client_keys_are_refused_on_load_and_in_the_keychain() {
        // A file of our own in the system's temp directory; never the user's list.
        let path = std::env::temp_dir().join(format!("torro-core-reserved-{}-{ACCOUNTS_FILE}", std::process::id()));
        let anna = Account::nextcloud("https://cloud.example.org", "anna");
        let intruder = Account { id: "client-a1b2c3d4".into(), ..anna.clone() };
        fs::write(&path, serde_json::to_vec(&[intruder.clone(), anna.clone()]).expect("json")).expect("written");
        let read = load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(read.expect("read"), [anna]);

        // Refused before the keychain is asked, so no test touches the user's keychain.
        assert!(matches!(intruder.secret(), Err(AccountError::ReservedId(_))));
        assert!(matches!(intruder.set_secret("x"), Err(AccountError::ReservedId(_))));
        assert!(matches!(intruder.delete_secret(), Err(AccountError::ReservedId(_))));
        assert!(is_reserved_id("client-") && !is_reserved_id("nextcloud:client-x@cloud"));
        // The keys of web search providers (issue #305) are no account's either.
        assert_eq!(search_key_entry(SearchProviderId::Brave), "websearch-brave");
        let provider = Account { id: search_key_entry(SearchProviderId::Brave), ..intruder.clone() };
        assert!(is_reserved_id(&provider.id) && !is_reserved_id("caldav:websearch-x@cloud"));
        assert!(matches!(provider.set_secret("x"), Err(AccountError::ReservedId(_))));
    }

    #[test]
    fn secrets_hide_in_debug_compare_whole_and_serialize_plain() {
        let secret = Secret::new("ghp_secret");
        assert_eq!(format!("{secret:?}"), "Secret(…)");
        assert_eq!(serde_json::to_value(&secret).expect("json"), "ghp_secret");
        assert_eq!(serde_json::from_str::<Secret>("\"ghp_secret\"").expect("parses"), secret);
        assert_ne!(secret, Secret::new("ghp_secreT"));
        assert_ne!(secret, Secret::new("ghp_secret2"));
        assert!(Secret::new(" \t").is_blank() && !secret.is_blank());
        let schema = schemars::schema_for!(Secret);
        assert_eq!(schema.get("type"), Some(&"string".into()));
        assert_eq!(schema.get("writeOnly"), Some(&true.into()));
    }
}
