//! The mail service of the core (task M2.6): keeps every mail account of `accounts.json` in sync
//! with its IMAP server, one account apart from the other, and hands out the account's command
//! connection and store to the mail commands (tasks M3.1 to M3.3).
//!
//! **Per account** ([`MailService`] keys them by account id, like the calendar service):
//!
//! - a worker task with its own IMAP session that waits in `IDLE` on the inbox and syncs it as
//!   soon as the server reports a change (push);
//! - a second session, the **command connection** ([`MailService::command`]): the sync of all
//!   folders runs on it every five minutes ([`sync`](super::sync)), and so do the mail commands;
//!   the sync takes it in small steps, so a command never waits for a whole folder;
//! - its store ([`SharedStore`]): one SQLite file, see [`super::store`];
//! - an indexer task (issue #136) that, after the first sync, fetches the texts of older messages
//!   into the search index, newest first, on the command connection between commands
//!   ([`sync::backfill`]); `mail.index_status` reads how far it is ([`MailService::index_progress`]).
//!
//! **Failures** stay with their account: a server that cannot be reached is tried again after
//! one minute, then two, four, eight and every 15 minutes; a refused password is shown at the
//! account ("Password was refused", in `accounts.list_accounts` and as an entry of the suite in
//! the inbox, task E2.1) and **not** tried again on its own: only once per click on "Retry"
//! ([`MailService::retry_sign_in`], issue #1030) or when the account is connected anew
//! ([`MailService::restart`] after `accounts.connect_mail`, task M2.7), so a server never locks
//! the account for too many wrong sign-ins. An account whose mail is switched off
//! (`MailSettings::services.mail`) is listed, never synced.
//!
//! **The password** (issue #1030) is read from the keychain when the core starts, where macOS may
//! ask once ([`MailService::start`]). Every later read is quiet ([`TokenStore::get_quietly`]): it
//! never shows a prompt, and a read that fails never stops an account that runs. A password that
//! cannot be read is read again quietly by the account's worker, after one minute, then two, four,
//! eight and every 15 minutes, so the mail comes again without a restart once the keychain lets it.
//! Only "Retry" reads so that the system may ask the person.
//!
//! **Changes** ([`MailChange`]): every folder sync that stored new messages, saw flags change on
//! the server or found messages gone sends one to [`MailService::subscribe`]rs: the inbox (task
//! E4.1) and change notices for the apps.
//!
//! **Connecting** (task M2.7, `accounts.connect_mail` in the core): [`MailService::check_sign_in`]
//! signs in to IMAP (and lists the folders, for the roles the server leaves open) and to SMTP
//! without sending anything, before anything is stored; [`MailService::save_account`] keeps the password
//! in the keychain and the account in `accounts.json`, [`MailService::restart`] starts it.
//! Changing settings ([`MailService::update`]) never touches servers or password, and removing an
//! account ([`MailService::remove`]) deletes its password, its entry and its store. A mail account
//! that syncs calendars too has one check for the inbox: its mail part and its calendar part from
//! the calendar service joined ([`MailService::account_checks`]).
//!
//! **Security.** The servers of a mail account come from people only: `accounts.connect_mail` takes
//! the app key alone, never a client key (`docs/api.md`, "Was nie nach außen geht", 5). So every
//! server a person typed is used as it is (issue #284): on the public internet, in the local network
//! or on this computer. The password comes from the keychain and goes to the IMAP and SMTP servers
//! only, never into an answer, a log or a `Debug` output. A host name is resolved once per
//! connection and the connection goes to exactly those addresses, the host name serving TLS alone
//! (task M2.7b), so what was resolved is what is reached. Certificates: those the system trusts, and
//! besides them only the ones a person confirmed for the account
//! (`MailAccountConfig::trusted_certificates`, [`Connector::trust_for`]); any other certificate ends
//! the connection before the login ([`SignInError::Untrusted`], [`MailError::Untrusted`]). Rights are
//! not checked here: the core checks a client's reach (`Rights::reaches_mail_account`) before it asks
//! this service.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::sync::{Mutex, Notify, OwnedMutexGuard, RwLock, broadcast};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use torro_core::Account;
use torro_core::account::{self, AccountKind, Secret};
use torro_core::i18n::{tr, trf};
use torro_ipc::mail::{
    IndexState, MailCacheAction, MailCacheEstimate, MailCacheJob, MailCacheJobState, MailCacheMode, MailCachePolicy,
    MailIndexProgress, MailSyncStatus, MailSyncTrigger,
};
use torro_ipc::{AccountInfo, FolderChoice, MailView, OpenRoleView, Response, ServiceState, SignInKind, SignInProblem};
use torro_mail::{Endpoint, MailAccountConfig, MailSettings, Role};
use torro_mail_imap::folders::{self, FolderList, OpenRole};
use torro_mail_imap::imap::{IdleEvent, ImapError, Session, Trust};
use torro_mail_imap::smtp::{SmtpError, SmtpSubmitter};
use torro_mail_imap::tls::Fingerprint;
use torro_pim::{AccountState, ProviderError};
use torro_pim_caldav::discover::is_public;

use super::check::SenderCheck;
use super::logos::{LogoSwitch, LogoWeb, SenderLogos};
use super::progress::SyncProgress;
use super::send::Outbox;
use super::store::MailStore;
use super::{AttachmentCache, MailDirs, MailStoreError, send, sync};
use crate::account::github::{SystemTokens, TokenStore};
use crate::account::keychain;
use crate::inbox::{AccountCheck, Health, Trouble};
use crate::pim::{NoKeychain, PimService, Reach, SYNC_PROBLEM_AFTER};

/// How many changes wait for a slow subscriber before it misses some ([`MailService::subscribe`]).
const EVENTS: usize = 256;

pub(super) type BackgroundSwitch = Arc<dyn Fn() -> bool + Send + Sync>;
type WorkflowMessageLocks = HashMap<(String, String), std::sync::Weak<Mutex<()>>>;

/// How often fetched attachments older than a day are deleted.
const PURGE_EVERY: Duration = Duration::from_secs(60 * 60);

/// When the sync runs and how patiently it connects again.
#[derive(Debug, Clone, Copy)]
struct Timing {
    /// All folders are synced this often (CONDSTORE or comparing UIDs).
    poll: Duration,
    /// The longest single `IDLE`, below the 29 minutes after which servers may drop an idle client.
    idle_max: Duration,
    /// The first wait after a failure; it doubles up to `retry_max`.
    retry_first: Duration,
    retry_max: Duration,
    /// Run the indexer task, which fetches older texts into the search index (issue #136). Tests
    /// run it by hand ([`MailService::backfill_now`]), so it never fetches behind their backs.
    index: bool,
    /// The longest a `mail.sync_status` with `after` waits for a change (issue #422).
    sync_wait: Duration,
    /// A waiting `mail.sync_status` answers no sooner than this after it came in, so a client asking
    /// again at once never gets more than two answers a second.
    sync_pace: Duration,
}

/// The core's timing (task M2.6): all folders every 5 minutes, back off up to 15 minutes.
const SYSTEM_TIMING: Timing = Timing {
    poll: Duration::from_secs(5 * 60),
    idle_max: Duration::from_secs(25 * 60),
    retry_first: Duration::from_secs(60),
    retry_max: Duration::from_secs(15 * 60),
    index: true,
    sync_wait: Duration::from_secs(25),
    sync_pace: Duration::from_millis(500),
};

/// Why a mail account could not be synced or a command could not run. The texts for people
/// ([`MailError::message`]) never hold the password.
#[derive(Debug)]
pub enum MailError {
    /// No mail account with this id, or its mail is switched off (`services.mail`).
    NotFound,
    /// No password is stored for the account on this device.
    NoPassword,
    /// The password cannot be read from the keychain now (issue #1030: on macOS access is not
    /// allowed yet, or the keychain is locked). Read again quietly later.
    Keychain,
    /// A sign-in of the account is tried already ([`MailService::retry_sign_in`]).
    Busy,
    /// The server refused the password, now or earlier: nothing is tried until the account is
    /// connected again.
    Auth,
    /// The server cannot be reached, or the connection dropped. Tried again later.
    Offline(String),
    /// The host may not be connected to: only a service without a home directory
    /// ([`MailService::without_home`], [`Connector::nowhere`]) answers this; nothing was sent.
    NotPublic,
    /// The server showed a certificate that is neither trusted by the system nor one the person
    /// confirmed for the account (issue #284): it changed since, or the system stopped trusting
    /// it. The connection ended before the login. A person has to look at it ("Server settings…"),
    /// so the account asks to sign in; the sync still tries again like [`MailError::Offline`]
    /// (nothing reaches the server, so no server locks the account), and a certificate that is
    /// set back heals the account on its own.
    Untrusted(Fingerprint),
    /// The server answered something unexpected or refused a command (also a folder or message
    /// that does not exist: [`ImapError::NotFound`]).
    Server(ImapError),
    /// The account's store on this computer failed.
    Store(MailStoreError),
}

impl MailError {
    /// The API error code (`docs/api.md`): `not-found`, `auth` (also for an untrusted certificate
    /// or a password the keychain does not give: a person has to act), `offline`, `busy` or `error`.
    pub fn code(&self) -> &'static str {
        match self {
            MailError::NotFound | MailError::Server(ImapError::NotFound(_)) => "not-found",
            MailError::NoPassword | MailError::Keychain | MailError::Auth | MailError::Untrusted(_) => "auth",
            MailError::Offline(_) => "offline",
            MailError::Busy => "busy",
            MailError::NotPublic | MailError::Server(_) | MailError::Store(_) => "error",
        }
    }

    /// The word for the core's log: the API code ([`MailError::code`]), but `keychain` for a password
    /// the keychain did not give, which the API counts as `auth` and the log must not mix up with a
    /// password the server refused (issue #1030).
    pub(crate) fn log_code(&self) -> &'static str {
        match self {
            MailError::Keychain => "keychain",
            other => other.code(),
        }
    }

    /// What happened, for people, in their language where the core has the words.
    pub fn message(&self) -> String {
        match self {
            MailError::NotFound => tr("No such mail account.").into(),
            MailError::NoPassword => tr("Sign in again: no password is stored on this device").into(),
            MailError::Keychain => tr("The password cannot be read from the keychain.").into(),
            MailError::Busy => tr("A sign-in of this account is being tried already.").into(),
            MailError::Auth => tr("Password was refused").into(),
            MailError::Offline(_) => tr("The server cannot be reached.").into(),
            MailError::NotPublic => tr("The mail server cannot be used.").into(),
            // Without the fingerprint: the person compares it where they confirm it.
            MailError::Untrusted(_) => {
                tr("The certificate of the mail server changed. Check it in Server settings.").into()
            }
            // Server words and folder names stay in the core's log ([`fmt::Display`]): they come
            // from outside and may reach an agent.
            MailError::Server(ImapError::NotFound(_)) => {
                tr("The mail server does not have this folder or message.").into()
            }
            MailError::Server(_) => tr("The mail server answered unexpectedly.").into(),
            MailError::Store(_) => tr("Mail cannot be kept on this device.").into(),
        }
    }

    /// The answer to a request that failed with this error.
    pub fn response(&self) -> Response {
        Response::Error { code: self.code().into(), message: self.message() }
    }

    /// What the inbox makes of it (task E2.1).
    fn trouble(&self) -> Trouble {
        match self {
            MailError::Auth => Trouble::SignInRefused,
            MailError::Keychain => Trouble::PasswordUnreadable,
            MailError::NoPassword => Trouble::PasswordMissing,
            // A person has to act: confirm the certificate again.
            MailError::Untrusted(_) => Trouble::SignInNeeded,
            _ => Trouble::SyncFailing,
        }
    }
}

impl fmt::Display for MailError {
    /// For the core's log: English, with the server's words where there are any.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MailError::NotFound => f.write_str("no such mail account"),
            MailError::NoPassword => f.write_str("no password stored"),
            MailError::Keychain => f.write_str("the password cannot be read from the keychain"),
            MailError::Busy => f.write_str("a sign-in is tried already"),
            MailError::Auth => f.write_str("the password was refused"),
            MailError::Offline(why) => write!(f, "offline: {why}"),
            MailError::NotPublic => f.write_str("the mail server may not be connected to"),
            // A fingerprint is no secret: the server shows it to everyone who connects.
            MailError::Untrusted(shown) => {
                write!(f, "the certificate of the mail server is not trusted (SHA-256 {shown})")
            }
            MailError::Server(err) => err.fmt(f),
            MailError::Store(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for MailError {}

/// Why a "Retry" failed ([`MailService::retry_sign_in`], issue #1030): the error, and whether the
/// account's sign-in problem shows how the try ended.
#[derive(Debug)]
pub struct RetryError {
    pub error: MailError,
    /// The try changed what `accounts.list_accounts` says about the account's sign-in: refused
    /// again, still unreadable or still missing (`last_attempt`), or another sign-in problem in place
    /// of the one before.
    pub shown: bool,
}

impl RetryError {
    /// The API error code: [`MailError::code`], but `error` in place of `auth` for a failure the
    /// account does not show (the server's certificate changed, the person declined the keychain
    /// while no password is saved). The windows leave an `auth` to the account's line of times, so
    /// such a try would end without a word.
    pub fn code(&self) -> &'static str {
        match self.error.code() {
            "auth" if !self.shown => "error",
            code => code,
        }
    }

    /// The answer to `accounts.retry_mail_sign_in`, with the core's words for the error.
    pub fn response(&self) -> Response {
        Response::Error { code: self.code().into(), message: self.error.message() }
    }
}

impl From<MailError> for RetryError {
    /// A failure before the try: nothing about the account changed.
    fn from(error: MailError) -> Self {
        RetryError { error, shown: false }
    }
}

impl From<ImapError> for MailError {
    fn from(err: ImapError) -> MailError {
        match err {
            // The server's words may name the login; the account shows its own text.
            ImapError::Auth(_) => MailError::Auth,
            ImapError::Offline(why) => MailError::Offline(why),
            ImapError::Untrusted(fingerprint) => MailError::Untrusted(fingerprint),
            other => MailError::Server(other),
        }
    }
}

impl From<MailStoreError> for MailError {
    fn from(err: MailStoreError) -> MailError {
        MailError::Store(err)
    }
}

/// A server of a mail account's sign-in, named when its check fails (task M2.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Imap,
    Smtp,
    CalDav,
}

impl Service {
    /// How people know it: `IMAP`, `SMTP`, `CalDAV` (the same in every language).
    pub fn name(self) -> &'static str {
        match self {
            Service::Imap => "IMAP",
            Service::Smtp => "SMTP",
            Service::CalDav => "CalDAV",
        }
    }
}

/// Why checking the sign-in of a mail account failed (`accounts.connect_mail`, task M2.7). Names
/// the server that failed, never with the server's words or the password: a server may echo the
/// login, and the answer may reach a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInError {
    /// The server refused the password (or the login name).
    Refused(Service),
    /// The server cannot be reached.
    Offline(Service),
    /// The host may not be connected to ([`MailError::NotPublic`]: only without a home
    /// directory); nothing was sent.
    NotPublic(Service),
    /// The server showed this certificate, which the system does not trust and the person has not
    /// confirmed for the account (issue #284). Nothing of the login was sent. The core answers
    /// `accounts.connect_mail` with `Response::UntrustedCertificate` for it.
    Untrusted(Service, Fingerprint),
    /// The server lacks what a secure sign-in needs (SMTP without STARTTLS or a login method).
    Unsupported(Service),
    /// No CalDAV answers at the CalDAV address, or none was given for calendars or tasks.
    NoCalendars,
    /// Anything else: an unexpected answer, a failed TLS handshake, an address that is no URL.
    Failed(Service),
}

impl SignInError {
    /// What a failed IMAP sign-in or folder listing means.
    fn imap(err: ImapError) -> SignInError {
        match err {
            ImapError::Auth(_) => SignInError::Refused(Service::Imap),
            ImapError::Offline(_) => SignInError::Offline(Service::Imap),
            ImapError::Untrusted(fingerprint) => SignInError::Untrusted(Service::Imap, fingerprint),
            ImapError::Protocol(_) | ImapError::NotFound(_) => SignInError::Failed(Service::Imap),
        }
    }

    /// What a failed check of a host of `service` ([`MailService::check_host`]) means.
    fn host(service: Service, err: MailError) -> SignInError {
        match err {
            MailError::NotPublic => SignInError::NotPublic(service),
            MailError::Offline(_) => SignInError::Offline(service),
            _ => SignInError::Failed(service),
        }
    }

    /// What a failed SMTP sign-in means.
    fn smtp(err: SmtpError) -> SignInError {
        match err {
            SmtpError::Auth => SignInError::Refused(Service::Smtp),
            SmtpError::Offline => SignInError::Offline(Service::Smtp),
            SmtpError::Unsupported => SignInError::Unsupported(Service::Smtp),
            SmtpError::Untrusted(fingerprint) => SignInError::Untrusted(Service::Smtp, fingerprint),
            SmtpError::Tls | SmtpError::Rejected { .. } | SmtpError::InvalidEnvelope | SmtpError::Protocol => {
                SignInError::Failed(Service::Smtp)
            }
        }
    }

    /// What a failed CalDAV sign-in (`CalDavClient::services`, `Core::check_caldav`) means.
    pub fn caldav(err: &ProviderError) -> SignInError {
        match err {
            ProviderError::Auth => SignInError::Refused(Service::CalDav),
            ProviderError::Offline => SignInError::Offline(Service::CalDav),
            _ => SignInError::NoCalendars,
        }
    }

    /// The API error code: `auth`, `offline`, `unsupported`, `not-found` or `error`. An untrusted
    /// certificate is `error` here; the core answers it with `Response::UntrustedCertificate`.
    pub fn code(&self) -> &'static str {
        match self {
            SignInError::Refused(_) => "auth",
            SignInError::Offline(_) => "offline",
            SignInError::Unsupported(_) => "unsupported",
            SignInError::NoCalendars => "not-found",
            SignInError::NotPublic(_) | SignInError::Untrusted(..) | SignInError::Failed(_) => "error",
        }
    }

    /// What happened, for people, naming the server.
    pub fn message(&self) -> String {
        let named = |text: &'static str, service: &Service| trf(text, &[("service", &service.name())]);
        match self {
            SignInError::Refused(service) => named("The {service} server refused the password.", service),
            SignInError::Offline(service) => named("The {service} server cannot be reached.", service),
            SignInError::NotPublic(service) => named("The {service} server cannot be used.", service),
            SignInError::Untrusted(service, _) => {
                named("The certificate of the {service} server is not trusted.", service)
            }
            SignInError::Unsupported(service) => named("The {service} server offers no secure sign-in.", service),
            SignInError::NoCalendars => tr("No calendar service answers at this address.").into(),
            SignInError::Failed(service) => named("The {service} server answered unexpectedly.", service),
        }
    }

    /// The answer to `accounts.connect_mail` that failed with this error. For
    /// [`SignInError::Untrusted`] only the fallback: the core answers it with the host and the
    /// fingerprint (`Response::UntrustedCertificate`).
    pub fn response(&self) -> Response {
        Response::Error { code: self.code().into(), message: self.message() }
    }
}

/// What changed in one folder of one account, as a sync found it on the server. Sent to
/// [`MailService::subscribe`]rs; at least one of the lists is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailChange {
    /// The account (`mail:<address>`).
    pub account: String,
    /// The folder's id (`f:…`).
    pub folder: String,
    /// The folder's role; `Some(Role::Inbox)` for new mail in the inbox.
    pub role: Option<Role>,
    /// Messages stored for the first time, newest first (message ids `m:…`). A large folder
    /// sends them in several changes, one per batch.
    pub new: Vec<String>,
    /// Messages whose flags changed on the server (read elsewhere, flagged …).
    pub flags: Vec<String>,
    /// Messages gone from the folder: deleted, expunged or moved to another folder (where they
    /// come back under a new id; a move of the core's own keeps the id, issue #205).
    pub removed: Vec<String>,
    /// The folder is synced for the first time, or anew after the server renumbered it: `new`
    /// holds what was there already, not what just arrived. The inbox (task E4.1) takes only
    /// recent mail from such a change.
    pub initial: bool,
}

impl MailChange {
    fn is_empty(&self) -> bool {
        self.new.is_empty() && self.flags.is_empty() && self.removed.is_empty()
    }
}

/// A caller that may read mail at all: the suite, or a client with read access to the area
/// `mail`. Which of the accounts it then sees is [`Mailbox::within`].
fn reads_mail(reach: Reach<'_>) -> bool {
    match reach {
        Reach::Suite => true,
        Reach::Client(rights) => rights.area(torro_ipc::api::Area::Mail).allows(torro_ipc::api::Access::Read),
    }
}

/// The store of one account, shared by its sync and the mail commands. Every call runs on a
/// blocking thread ([`SharedStore::run`]), so a slow disk never stalls the runtime.
///
/// Beside the one connection that writes there is a second that only reads (issue #395,
/// [`SharedStore::read`]), opened on first use: what reads the whole store for a person waiting –
/// the statistics, the category previews – goes there and does not queue behind the sync.
#[derive(Debug, Clone)]
pub struct SharedStore {
    writer: Arc<StdMutex<MailStore>>,
    /// The reading connection, opened by the first [`SharedStore::read`]. It goes with the last
    /// clone, together with the writer.
    reader: Arc<StdMutex<Reader>>,
    /// The account and the file, taken when the store was opened: the reader opens the same file
    /// without waiting for the writer's lock to ask it.
    place: Arc<(String, PathBuf, MailDirs)>,
}

impl SharedStore {
    fn new(store: MailStore) -> SharedStore {
        let place = Arc::new((store.account().to_string(), store.path().to_path_buf(), store.dirs().clone()));
        SharedStore { writer: Arc::new(StdMutex::new(store)), reader: Arc::new(StdMutex::new(Reader::Closed)), place }
    }

    /// Waits until every handle of this store is dropped, at most `limit`: the sync, the inbox
    /// feed and running commands each hold one for a moment. Windows cannot delete a database
    /// that is still open, so [`MailService::remove`] waits here before deleting the files. A read
    /// holds a whole handle while it runs ([`SharedStore::read`]), so the reader is closed too.
    async fn closed(self, limit: Duration) {
        let store = Arc::downgrade(&self.writer);
        drop(self);
        let deadline = tokio::time::Instant::now() + limit;
        while store.strong_count() > 0 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Runs `work` on the store on a blocking thread and hands back its result. One call at a time
    /// per account; keep `work` short (one transaction, or a few).
    pub async fn run<T, F>(&self, work: F) -> Result<T, MailStoreError>
    where
        T: Send + 'static,
        F: FnOnce(&MailStore) -> Result<T, MailStoreError> + Send + 'static,
    {
        let store = Arc::clone(&self.writer);
        tokio::task::spawn_blocking(move || {
            // A panic in a query leaves the connection usable; SQLite rolled back what was open.
            let store = store.lock().unwrap_or_else(PoisonError::into_inner);
            work(&store)
        })
        .await
        .map_err(|err| MailStoreError::Io(io::Error::other(format!("the mail store task failed: {err}"))))?
    }

    /// [`SharedStore::run`] for `work` that only reads, over the second connection (issue #395):
    /// it sees the last committed state and waits neither for the sync nor for the indexing. One
    /// read at a time per account.
    ///
    /// Should the reader not open, or `work` fail on it, `work` runs on the writer as before, and
    /// the reader is closed. It is opened again at the next read, but after a failed opening only
    /// once [`READER_RETRY`] has passed – one line in the log per try, not one per read.
    pub async fn read<T, F>(&self, work: F) -> Result<T, MailStoreError>
    where
        T: Send + 'static,
        F: Fn(&MailStore) -> Result<T, MailStoreError> + Send + 'static,
    {
        // The whole handle, not only the reader: [`SharedStore::closed`] counts the writer's.
        let shared = self.clone();
        tokio::task::spawn_blocking(move || {
            let (account, path, dirs) = &*shared.place;
            let mut reader = shared.reader.lock().unwrap_or_else(PoisonError::into_inner);
            let due = match &*reader {
                Reader::Open(_) => false,
                Reader::Closed => true,
                Reader::Failed(at) => at.elapsed() >= READER_RETRY,
            };
            if due {
                *reader = match MailStore::open_reader(account, path, dirs) {
                    Ok(store) => Reader::Open(store),
                    Err(err) => {
                        eprintln!("torroworkplace: mail store of {account} reads over the writer: {err}");
                        Reader::Failed(std::time::Instant::now())
                    }
                };
            }
            if let Reader::Open(store) = &*reader {
                match work(store) {
                    Ok(answer) => return Ok(answer),
                    Err(err) => {
                        eprintln!(
                            "torroworkplace: a read of the mail store of {account} failed, asking the writer: {err}"
                        );
                        *reader = Reader::Closed;
                    }
                }
            }
            drop(reader);
            let store = shared.writer.lock().unwrap_or_else(PoisonError::into_inner);
            work(&store)
        })
        .await
        .map_err(|err| MailStoreError::Io(io::Error::other(format!("the mail store task failed: {err}"))))?
    }
}

/// The reading connection of a [`SharedStore`].
#[derive(Debug)]
enum Reader {
    /// Not opened yet, or closed after a read failed on it.
    Closed,
    Open(MailStore),
    /// It could not be opened at this moment: the reads go over the writer until
    /// [`READER_RETRY`] has passed.
    Failed(std::time::Instant),
}

/// How long the reads of a store go over its writer after its reader could not be opened.
const READER_RETRY: Duration = Duration::from_secs(60);

/// The command connection of one account, taken by one command at a time
/// ([`MailService::command`]). Other commands, and the sync's next step, wait until it is
/// released or dropped.
///
/// **Release only what worked.** Call [`Command::release`] when every call on the session
/// succeeded, so the next command uses the same connection. Dropping it instead (after an error,
/// or when the future using it is dropped half-way) closes the connection, and the next command
/// connects anew: a session that failed or was cut off in the middle of a command is never used
/// again. Keep it no longer than the command needs, and never wait for a sync while holding it:
/// the sync takes it between its steps.
pub struct Command {
    slot: OwnedMutexGuard<Option<Session>>,
    session: Session,
    #[allow(dead_code, reason = "used from the mail commands, tasks M3.1 to M3.3")]
    store: SharedStore,
}

impl Command {
    /// The signed-in session. No folder is promised to be open: call `Session::select` (or check
    /// `Session::selected`) before message commands.
    pub fn session(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The account's store.
    #[allow(dead_code, reason = "used from the mail commands, tasks M3.1 to M3.3")]
    pub fn store(&self) -> &SharedStore {
        &self.store
    }

    /// Hands the connection back for the next command. Only after every call succeeded.
    pub fn release(self) {
        let Command { mut slot, session, .. } = self;
        *slot = Some(session);
    }
}

impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Command").field("session", &self.session).finish_non_exhaustive()
    }
}

/// How connections are made: which certificates are trusted, which addresses may be connected to,
/// how host names are resolved and how an SMTP sign-in is checked. The core uses
/// [`Connector::system`]; tests a local server with a test CA and a fake SMTP check.
#[derive(Debug, Clone)]
struct Connector {
    /// What every account trusts; an account adds the certificates a person confirmed
    /// ([`Connector::trust_for`]).
    trust: Trust,
    /// Which addresses may be connected to: all of them in the core (issue #284, the servers come
    /// from people only), none at all for [`Connector::nowhere`].
    allowed: fn(IpAddr) -> bool,
    smtp: SmtpCheck,
    lookup: Lookup,
}

/// The name lookups of tests: host and port in, the addresses out.
#[cfg(test)]
type FakeLookup = Arc<dyn Fn(&str, u16) -> Vec<SocketAddr> + Send + Sync>;

/// How [`Connector::resolve`] resolves a host name. Only there: every connection then goes to the
/// addresses it found (task M2.7b).
#[derive(Clone)]
enum Lookup {
    /// The operating system's resolver (`getaddrinfo`), as every connection of the suite.
    System,
    /// Tests: answers from a function, never from a DNS server.
    #[cfg(test)]
    Fake(FakeLookup),
}

impl fmt::Debug for Lookup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Lookup::System => f.write_str("System"),
            #[cfg(test)]
            Lookup::Fake(_) => f.write_str("Fake"),
        }
    }
}

/// The SMTP check of tests: server, login and password in, the outcome out.
#[cfg(test)]
type FakeSmtp = Arc<dyn Fn(&Endpoint, &str, &Secret) -> Result<(), SmtpError> + Send + Sync>;

/// How [`Connector::check_smtp`] checks an SMTP sign-in.
#[derive(Clone)]
enum SmtpCheck {
    /// At the server, with `SmtpSubmitter::check_login_pinned` (TLS or STARTTLS, nothing sent).
    Server,
    /// Tests: decides without a connection, from server, login and password; no pin is used.
    #[cfg(test)]
    Fake(FakeSmtp),
}

impl fmt::Debug for SmtpCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SmtpCheck::Server => f.write_str("Server"),
            #[cfg(test)]
            SmtpCheck::Fake(_) => f.write_str("Fake"),
        }
    }
}

impl Connector {
    /// The core's connections: any address (issue #284), the system's trust store.
    fn system() -> Connector {
        Connector { trust: Trust::System, allowed: |_| true, smtp: SmtpCheck::Server, lookup: Lookup::System }
    }

    /// Connections nowhere: no address is allowed ([`MailService::without_home`]).
    fn nowhere() -> Connector {
        Connector { trust: Trust::System, allowed: |_| false, smtp: SmtpCheck::Server, lookup: Lookup::System }
    }

    /// What a server of an account with the trusted certificates `pins`
    /// (`MailAccountConfig::trusted_certificates`) is checked against: this connector's trust
    /// plus exactly those certificates. An entry that is no fingerprint is left out (the core
    /// checks every one before it is stored).
    fn trust_for(&self, pins: &[String]) -> Trust {
        self.trust.clone().with_pins(fingerprints(pins))
    }

    /// Checks the host of `server` ([`Connector::addresses`]), then signs in to SMTP as `login` at
    /// those addresses, trusting the certificates `pins` besides the system's, and says `QUIT`
    /// without sending anything. Answers with the pin the server's certificate matched (`None`
    /// when the system trusted it).
    async fn check_smtp(
        &self,
        server: &Endpoint,
        login: &str,
        password: &Secret,
        pins: &[String],
    ) -> Result<Option<Fingerprint>, SignInError> {
        let addresses =
            self.addresses(&server.host, server.port).await.map_err(|err| SignInError::host(Service::Smtp, err))?;
        let checked = match &self.smtp {
            SmtpCheck::Server => {
                SmtpSubmitter::new(server.clone(), login, password.clone())
                    .trusting(fingerprints(pins))
                    .pinned_to(addresses)
                    .check_login_pinned()
                    .await
            }
            #[cfg(test)]
            SmtpCheck::Fake(check) => check(server, login, password).map(|()| None),
        };
        checked.map_err(SignInError::smtp)
    }

    /// Checks the host ([`Connector::addresses`]), then connects to those addresses and signs in,
    /// trusting the certificates the account keeps ([`Connector::trust_for`]).
    async fn connect(&self, config: &MailAccountConfig, login: &str, password: &Secret) -> Result<Session, MailError> {
        let addresses = self.addresses(&config.imap.host, config.imap.port).await?;
        let trust = self.trust_for(&config.trusted_certificates);
        Ok(Session::connect_to(&addresses, &config.imap, login, password, &trust).await?)
    }

    /// The addresses of `host` at `port`, when it has any and every one is allowed (all of them in
    /// the core, issue #284). The name is resolved here only: every connection goes to exactly
    /// these addresses, the host name serving for TLS alone (`Session::connect_to`,
    /// `SmtpSubmitter::pinned_to`, task M2.7b), so what was resolved is what is reached.
    ///
    /// [`MailError::Offline`] when the name cannot be resolved, [`MailError::NotPublic`] when it
    /// has no address or one that is not allowed ([`Connector::nowhere`]).
    async fn addresses(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, MailError> {
        let found = self.resolve(host, port).await?;
        if found.is_empty() || !found.iter().all(|address| (self.allowed)(address.ip())) {
            return Err(MailError::NotPublic);
        }
        Ok(found)
    }

    /// What `host` at `port` resolves to now; [`MailError::Offline`] when it cannot be resolved.
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, MailError> {
        match &self.lookup {
            Lookup::System => Ok(tokio::net::lookup_host((host, port))
                .await
                .map_err(|err| MailError::Offline(format!("cannot resolve the mail server: {}", err.kind())))?
                .collect()),
            #[cfg(test)]
            Lookup::Fake(lookup) => Ok(lookup(host, port)),
        }
    }
}

/// The trusted certificates `pins` (`MailAccountConfig::trusted_certificates`) as fingerprints, in
/// their order; an entry that is none is left out.
fn fingerprints(pins: &[String]) -> Vec<Fingerprint> {
    pins.iter().filter_map(|pin| pin.parse().ok()).collect()
}

/// How an account stands: the last sync and what went wrong since.
#[derive(Debug, Default, Clone)]
struct Status {
    last_sync: Option<DateTime<Utc>>,
    problem: Option<String>,
    /// What the inbox makes of the problem, and since when it stands.
    trouble: Option<(Trouble, DateTime<Utc>)>,
    /// When the last [`MailService::retry_sign_in`] failed (issue #1030); gone with the next sync
    /// that works.
    last_attempt: Option<DateTime<Utc>>,
}

impl Status {
    fn synced(&mut self, now: DateTime<Utc>) {
        *self = Status { last_sync: Some(now), problem: None, trouble: None, last_attempt: None };
    }

    /// The sign-in problem for `accounts.list_accounts` (issue #1030): a refused, unreadable or
    /// missing password; `None` for every other state.
    fn sign_in(&self) -> Option<SignInProblem> {
        let (trouble, since) = self.trouble?;
        let kind = match trouble {
            Trouble::SignInRefused => SignInKind::Refused,
            Trouble::PasswordUnreadable => SignInKind::Unreadable,
            Trouble::PasswordMissing => SignInKind::Missing,
            Trouble::SignInNeeded | Trouble::SyncFailing => return None,
        };
        Some(SignInProblem { kind, since, last_attempt: self.last_attempt })
    }

    /// Notes `err` at `now`; the same trouble keeps the time it started. Another trouble starts
    /// anew, without the time of a "Retry" that failed for the one before (issue #1030).
    fn failed(&mut self, err: &MailError, now: DateTime<Utc>) {
        let trouble = err.trouble();
        self.problem = Some(err.message());
        self.trouble = match self.trouble {
            Some((same, since)) if same == trouble => Some((trouble, since)),
            _ => {
                self.last_attempt = None;
                Some((trouble, now))
            }
        };
    }

    /// A "Retry" that failed with `err` at `now` (issue #1030), when the account's trouble is still
    /// `before`, the one it was tried for, and `err` is that trouble once more: the server refused the
    /// password again, the keychain did not give it again. A try that ended in another trouble is no
    /// "tried again" of that one: it shows as new. A try that never got that far (the server could not
    /// be reached, its certificate changed) says nothing about the trouble, so the line of times stays
    /// as it was ("refused again" would be untrue); the answer to the click tells what happened.
    fn tried(&mut self, before: Option<Trouble>, err: &MailError, now: DateTime<Utc>) {
        if before.is_some() && self.trouble.map(|(trouble, _)| trouble) == before && Some(err.trouble()) == before {
            self.last_attempt = Some(now);
        }
    }

    /// As the calendar accounts (task E2.1): a refused or missing sign-in is a problem at once,
    /// failing syncs after [`SYNC_PROBLEM_AFTER`]; fine after a sync that worked.
    fn health(&self, now: DateTime<Utc>) -> Health {
        match self.trouble {
            Some((Trouble::SyncFailing, since)) if now - since <= SYNC_PROBLEM_AFTER => Health::Unsure,
            Some((trouble, since)) => Health::Problem { trouble, since },
            None if self.last_sync.is_some() => Health::Fine,
            None => Health::Unsure,
        }
    }
}

/// Whether a failed "Retry" shows in the account's sign-in problem (issue #1030, [`RetryError::shown`]):
/// one is there after it, and it is another than `before` (its `last_attempt` is new, or it is another
/// problem since another time). A try that left the problem as it was, or ended in a trouble that is no
/// sign-in problem (a changed certificate), shows nowhere but in the answer.
fn shows_try(before: Option<&SignInProblem>, after: Option<&SignInProblem>) -> bool {
    after.is_some() && after != before
}

/// The flag changes of one account on their way to the server (issue #318), so a folder sync does
/// not put back flags the server reported before such a change reached it. `mail.set_flags`
/// changes the store first and the server after ("optimistic", [`super::write`]), the inbox marks
/// done mail read on the server first and in the store after ([`super::inbox_feed::set_seen`]); a
/// sync that read the server's flags in between would write the old ones over the new.
///
/// Keyed by folder id and UID. A message is **held** while a change of it is open, or when one
/// began or ended since the sync of its folder started ([`FlagsUnderway::sync_started`]): what the
/// server reported to that sync may be from before the change. Only one sync runs per account
/// ([`Mailbox::one_sync`]), so one set of touched messages is enough.
#[derive(Debug, Default)]
pub(crate) struct FlagsUnderway {
    /// How many changes of each message are open.
    open: BTreeMap<(String, u32), usize>,
    /// Messages whose change began or ended since the sync of their folder started.
    touched: BTreeSet<(String, u32)>,
}

impl FlagsUnderway {
    /// A change of `uids` in `folder` begins: before the store shows it.
    fn begin(&mut self, folder: &str, uids: &[u32]) {
        for &uid in uids {
            let key = (folder.to_string(), uid);
            *self.open.entry(key.clone()).or_default() += 1;
            self.touched.insert(key);
        }
    }

    /// The change [`FlagsUnderway::begin`] noted has reached the server, or was put back.
    fn end(&mut self, folder: &str, uids: &[u32]) {
        for &uid in uids {
            let key = (folder.to_string(), uid);
            if let Some(count) = self.open.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    self.open.remove(&key);
                }
            }
            self.touched.insert(key);
        }
    }

    /// The sync of `folder` starts, before it asks the server: changes done by now reached the
    /// server before it answers.
    pub(crate) fn sync_started(&mut self, folder: &str) {
        self.touched.retain(|(touched, _)| touched != folder);
    }

    /// The sync of `folder` must not write the server's flags of `uid` into the store.
    pub(crate) fn held(&self, folder: &str, uid: u32) -> bool {
        let key = (folder.to_string(), uid);
        self.open.contains_key(&key) || self.touched.contains(&key)
    }
}

/// An open flag change ([`Mailbox::hold_flags`]); dropping it ends the change, on every way out.
pub(crate) struct FlagsHeld {
    underway: Arc<StdMutex<FlagsUnderway>>,
    folder: String,
    uids: Vec<u32>,
}

impl Drop for FlagsHeld {
    fn drop(&mut self) {
        self.underway.lock().unwrap_or_else(PoisonError::into_inner).end(&self.folder, &self.uids);
    }
}

/// What the keychain gave for the password of a mail account (issue #1030).
#[derive(Clone, PartialEq, Eq)]
enum Password {
    Known(Secret),
    /// None is stored on this device: the account waits until it is signed in again.
    Missing,
    /// The keychain did not give it now: the worker reads it again quietly.
    Unreadable,
}

impl Password {
    /// What the keychain answered: a password, none, or an error (never with the password).
    fn read(read: Result<Option<Secret>, String>) -> Password {
        match read {
            Ok(Some(secret)) => Password::Known(secret),
            Ok(None) => Password::Missing,
            Err(_) => Password::Unreadable,
        }
    }
}

impl fmt::Debug for Password {
    /// Never the password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Password::Known(_) => "Known",
            Password::Missing => "Missing",
            Password::Unreadable => "Unreadable",
        })
    }
}

/// One mail account as the service holds it: what it needs to connect, its store, its state.
/// Shared by its worker, the commands and `accounts.sync`.
pub(crate) struct Mailbox {
    account: Account,
    config: MailAccountConfig,
    settings: MailSettings,
    /// Changes while the account runs: an unreadable password read again ([`Mailbox::read_quietly`],
    /// [`MailService::retry_sign_in`]).
    password: StdMutex<Password>,
    /// Where the password is read again from (issue #1030).
    secrets: Arc<dyn TokenStore>,
    /// One sign-in at a time with the account's password (issue #1030): a [`MailService::retry_sign_in`]
    /// from reading the password to the server's verdict, the worker's quiet read with the sign-in after
    /// it ([`Mailbox::read_after_wait`]), and every other login ([`Mailbox::connect`],
    /// [`MailService::smtp`]). So nothing signs in beside a retry with a password it just read: a
    /// refused one reaches the server once.
    trying: Mutex<()>,
    /// One "Retry" at a time ([`MailService::retry_sign_in`]): a second click while one runs is `busy`.
    /// A click while the worker or a command signs in ([`Mailbox::trying`]) waits for it instead.
    retrying: Mutex<()>,
    /// `None` when the account's mail is switched off, or its store could not be opened (then
    /// `status` says why).
    store: Option<SharedStore>,
    attachment_cache: Option<AttachmentCache>,
    status: StdMutex<Status>,
    /// The command connection; `None` until the first command or after one failed.
    command: Arc<Mutex<Option<Session>>>,
    /// One folder sync at a time per account: the inbox sync of the IDLE connection and the sync
    /// of all folders compare the store with the server and must not overlap.
    sync_lock: Mutex<()>,
    /// The flag changes on their way to the server, which the sync leaves alone. Shared, because
    /// the sync checks it inside its store call, on a blocking thread.
    underway: Arc<StdMutex<FlagsUnderway>>,
    /// Wakes the worker from its wait after a failure (a sync that worked in between).
    resume: Notify,
    /// The inbox's path as the server names it (`INBOX` until the folders were listed).
    inbox: StdMutex<String>,
    /// The roles the server leaves open (with the person's picks applied) and their candidate
    /// folders, as the last folder sync listed them ([`Mailbox::note_folders`], task M2.8). Kept
    /// here so `accounts.list_accounts` answers without asking the server; empty until the first
    /// folder sync of this mailbox.
    open_roles: StdMutex<Vec<OpenRoleView>>,
    /// The last step of the indexer reached the server and found texts to fetch (issue #136):
    /// `indexing` in `mail.index_status`; `waiting` while it is not.
    indexing: AtomicBool,
    /// Where its sync stands (`mail.sync_status`, issue #422); a mailbox of the account opened
    /// anew takes it over ([`SyncProgress::after`]).
    progress: Arc<SyncProgress>,
    events: broadcast::Sender<MailChange>,
    connector: Connector,
    timing: Timing,
    /// The service's logos and DKIM check (issue #453).
    logos: Arc<SenderLogos>,
    check: Arc<SenderCheck>,
}

impl Mailbox {
    /// The account's id (`mail:<address>`).
    pub(crate) fn id(&self) -> &str {
        &self.account.id
    }

    /// The logos of checked senders (issue #453).
    pub(crate) fn logos(&self) -> &Arc<SenderLogos> {
        &self.logos
    }

    /// The DKIM check of a mail's sender (issue #453).
    pub(crate) fn sender_check(&self) -> &SenderCheck {
        &self.check
    }

    /// Mail is on, there is a password (or one the keychain will give later) and a store: the
    /// account is synced.
    fn syncs(&self) -> bool {
        self.settings.services.mail && self.password_state() != Password::Missing && self.store.is_some()
    }

    fn password_state(&self) -> Password {
        self.password.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set_password(&self, password: Password) {
        *self.password.lock().unwrap_or_else(PoisonError::into_inner) = password;
    }

    /// The password to sign in with: [`MailError::NoPassword`] when none is stored,
    /// [`MailError::Keychain`] while the keychain does not give it.
    fn password(&self) -> Result<Secret, MailError> {
        match self.password_state() {
            Password::Known(secret) => Ok(secret),
            Password::Missing => Err(MailError::NoPassword),
            Password::Unreadable => Err(MailError::Keychain),
        }
    }

    /// Reads the password again without a keychain prompt (issue #1030) and keeps what it got. A
    /// read that fails changes nothing: the password stays unreadable.
    async fn read_quietly(&self) {
        let (secrets, account) = (Arc::clone(&self.secrets), self.account.clone());
        match keychain(move || secrets.get_quietly(&account)).await {
            Ok(Some(secret)) => self.set_password(Password::Known(secret)),
            Ok(None) => self.set_password(Password::Missing),
            // The id and that it failed, never the keychain's words: they could name more.
            Err(_) => eprintln!("torroworkplace: the password of {} cannot be read yet", self.id()),
        }
    }

    /// The store, or [`MailError::NotFound`] for an account whose mail is off and
    /// [`MailError::Store`] when it could not be opened.
    pub(crate) fn store(&self) -> Result<SharedStore, MailError> {
        match (&self.store, self.settings.services.mail) {
            (Some(store), _) => Ok(store.clone()),
            (None, false) => Err(MailError::NotFound),
            (None, true) => Err(MailError::Store(MailStoreError::Io(io::Error::other("the mail store is not open")))),
        }
    }

    pub(crate) fn attachment_cache(&self) -> Option<AttachmentCache> {
        self.attachment_cache.clone()
    }

    /// `reach` may see this account: the suite always, a client when its rights name it.
    fn within(&self, reach: Reach<'_>) -> bool {
        match reach {
            Reach::Suite => true,
            Reach::Client(rights) => rights.reaches_mail_account(self.id()),
        }
    }

    /// The folders the person picked for roles the server left open (task M2.3).
    pub(crate) fn folder_roles(&self) -> &BTreeMap<Role, String> {
        &self.settings.folder_roles
    }

    pub(crate) fn inbox_path(&self) -> String {
        self.inbox.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn set_inbox_path(&self, path: &str) {
        *self.inbox.lock().unwrap_or_else(PoisonError::into_inner) = path.to_string();
    }

    /// Notes the roles `list` leaves open, each with its candidates' names and paths (task M2.8),
    /// for [`MailView::open_roles`]. The folder sync calls it with every listing it makes with the
    /// person's picks ([`Mailbox::folder_roles`]), so a picked role is no longer open. Names and
    /// paths come from the server: they are shown, never acted on.
    pub(crate) fn note_folders(&self, list: &FolderList) {
        let name_of = |path: &str| {
            list.folders.iter().find(|folder| folder.path == path).map_or_else(|| path.to_string(), |f| f.name.clone())
        };
        let open = list
            .open
            .iter()
            .map(|open| OpenRoleView {
                role: open.role,
                candidates: open
                    .candidates
                    .iter()
                    .map(|path| FolderChoice { name: name_of(path), path: path.clone() })
                    .collect(),
            })
            .collect();
        *self.open_roles.lock().unwrap_or_else(PoisonError::into_inner) = open;
    }

    /// Notes whether the indexer is fetching texts now ([`Mailbox::indexing`]).
    pub(crate) fn note_indexing(&self, indexing: bool) {
        self.indexing.store(indexing, Ordering::Release);
    }

    /// How far the account's search index is (`mail.index_status`); `None` without a store.
    async fn index_progress(&self) -> Result<Option<MailIndexProgress>, MailError> {
        let Ok(store) = self.store() else { return Ok(None) };
        let (messages, indexed, text_unavailable) = store.run(|store| store.index_breakdown()).await?;
        let state = match (indexed.saturating_add(text_unavailable) >= messages, self.indexing.load(Ordering::Acquire))
        {
            (true, _) => IndexState::Complete,
            (false, true) => IndexState::Indexing,
            (false, false) => IndexState::Waiting,
        };
        Ok(Some(MailIndexProgress { account: self.id().to_string(), messages, indexed, text_unavailable, state }))
    }

    /// Where its sync stands ([`SyncProgress`]).
    pub(crate) fn progress(&self) -> &SyncProgress {
        &self.progress
    }

    /// One folder sync at a time ([`Mailbox::sync_lock`]).
    pub(crate) async fn one_sync(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.sync_lock.lock().await
    }

    /// The flag changes on their way to the server ([`FlagsUnderway`]). Lock it only briefly and
    /// never across an `.await`.
    pub(crate) fn underway(&self) -> Arc<StdMutex<FlagsUnderway>> {
        Arc::clone(&self.underway)
    }

    /// Notes a change of the flags of `uids` in `folder` (a folder id) until the returned guard is
    /// dropped. Take it before the store shows the change.
    pub(crate) fn hold_flags(&self, folder: &str, uids: &[u32]) -> FlagsHeld {
        self.underway.lock().unwrap_or_else(PoisonError::into_inner).begin(folder, uids);
        FlagsHeld { underway: self.underway(), folder: folder.to_string(), uids: uids.to_vec() }
    }

    /// Sends `change` to the subscribers, unless it is empty. Nobody listening is fine.
    pub(crate) fn announce(&self, change: MailChange) {
        if !change.is_empty() {
            let _ = self.events.send(change);
        }
    }

    /// The changes of this account alone, for the sync's tests.
    #[cfg(test)]
    pub(crate) fn subscribe(&self) -> broadcast::Receiver<MailChange> {
        self.events.subscribe()
    }

    fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn note_synced(&self) {
        let had_trouble = {
            let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
            let had = status.trouble.is_some();
            status.synced(Utc::now());
            had
        };
        // A worker waiting after a failure need not wait any longer.
        if had_trouble {
            self.resume.notify_one();
        }
    }

    fn note_failure(&self, err: &MailError) {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).failed(err, Utc::now());
    }

    /// Waits until a "Retry" that runs is done ([`Mailbox::trying`]): its one sign-in is the only
    /// one, and the worker goes on with what it found (a refusal stops the worker before it signs in).
    async fn after_retry(&self) {
        drop(self.trying.lock().await);
    }

    /// The account's trouble now, without since when.
    fn trouble(&self) -> Option<Trouble> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).trouble.map(|(trouble, _)| trouble)
    }

    /// A "Retry" for the trouble `before` failed with `err` at `now` (issue #1030, [`Status::tried`]).
    fn note_attempt(&self, before: Option<Trouble>, err: &MailError, now: DateTime<Utc>) {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).tried(before, err, now);
    }

    /// The account's sign-in problem as `accounts.list_accounts` shows it ([`Status::sign_in`]).
    fn sign_in_problem(&self) -> Option<SignInProblem> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).sign_in()
    }

    /// A "Retry" worked (issue #1030): no "tried again" is left from a try before it.
    fn forget_attempt(&self) {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).last_attempt = None;
    }

    /// One sign-in with `password` (issue #1030, [`MailService::retry_sign_in`]), also past a
    /// refusal noted before: exactly one login at the server. When it is taken, the refusal is gone,
    /// the session becomes the command connection and the worker goes on at once. When it fails,
    /// the account's trouble stays as it was, also when the server cannot be reached.
    ///
    /// A password that was unreadable or missing before is no trouble any more once it is read: a
    /// refusal turns it into [`Trouble::SignInRefused`], any other failure into what the worker
    /// would note, and the worker goes on with it.
    async fn sign_in_once(&self, password: &Secret) -> Result<(), MailError> {
        let session = match self.connector.connect(&self.config, &self.account.login_name, password).await {
            Ok(session) => session,
            Err(err) => {
                let outdated = matches!(self.trouble(), Some(Trouble::PasswordUnreadable | Trouble::PasswordMissing));
                if matches!(err, MailError::Auth) || outdated {
                    self.note_failure(&err);
                }
                if outdated && !matches!(err, MailError::Auth) {
                    self.resume.notify_one();
                }
                return Err(err);
            }
        };
        self.note_signed_in();
        self.keep_command(session);
        self.resume.notify_one();
        Ok(())
    }

    /// `session`, signed in just now, becomes the command connection. A command holding the connection
    /// keeps its own; this one is simply closed then.
    fn keep_command(&self, session: Session) {
        if let Ok(mut slot) = self.command.try_lock()
            && slot.is_none()
        {
            *slot = Some(session);
        }
    }

    /// The worker after a wait (issue #1030): a password the keychain did not give is read again quietly,
    /// and one read so is signed in with once. Both while no "Retry" runs or starts ([`Mailbox::trying`]),
    /// so a retry's sign-in stays the only one: a password the worker read while the retry waited for the
    /// system's question would otherwise go to the server beside the retry's, and a refused one would be
    /// refused twice. A retry on its way is waited for first, as [`Mailbox::after_retry`] does.
    ///
    /// The failure of that sign-in, for the worker to note as one of its own; `None` when nothing was
    /// tried or the server took it (the session becomes the command connection then).
    async fn read_after_wait(&self) -> Option<MailError> {
        let _trying = self.trying.lock().await;
        // "Retry" may have read it meanwhile ([`MailService::retry_sign_in`]).
        if self.password_state() != Password::Unreadable {
            return None;
        }
        self.read_quietly().await;
        if !matches!(self.password_state(), Password::Known(_)) {
            return None;
        }
        match self.connect_holding().await {
            Ok(session) => {
                self.keep_command(session);
                None
            }
            Err(err) => Some(err),
        }
    }

    /// The server took the password (issue #1030): a sign-in trouble is over at once, not only
    /// after the first sync of all folders, so the mail window does not offer "Retry" again in
    /// between.
    fn note_signed_in(&self) {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(
            status.trouble,
            Some((Trouble::SignInRefused | Trouble::PasswordUnreadable | Trouble::PasswordMissing, _))
        ) {
            status.trouble = None;
            status.problem = None;
            status.last_attempt = None;
        }
    }

    /// The password was refused earlier; nothing is tried before the account is connected anew.
    fn refused(&self) -> bool {
        matches!(self.status().trouble, Some((Trouble::SignInRefused, _)))
    }

    /// A new signed-in session. A refused password is noted at the account at once.
    ///
    /// Every login with the account's password goes through here or through a "Retry"
    /// ([`Mailbox::sign_in_once`]): the worker's sync and IDLE connections, the command connection of
    /// the commands, the indexer and the sync ([`Mailbox::command`]), and sessions of their own
    /// ([`MailService::own_session`]). It waits while a sign-in try runs ([`Mailbox::trying`]) and holds
    /// it until the server answered, so it neither signs in beside a retry with a password the retry
    /// just read nor misses the retry's verdict (issue #1030).
    pub(crate) async fn connect(&self) -> Result<Session, MailError> {
        let _trying = self.trying.lock().await;
        self.connect_holding().await
    }

    /// [`Mailbox::connect`] for whom already holds [`Mailbox::trying`].
    async fn connect_holding(&self) -> Result<Session, MailError> {
        if self.refused() {
            return Err(MailError::Auth);
        }
        let password = self.password()?;
        let session = self.connector.connect(&self.config, &self.account.login_name, &password).await;
        match &session {
            Ok(_) => self.note_signed_in(),
            Err(err @ MailError::Auth) => self.note_failure(err),
            Err(_) => {}
        }
        session
    }

    /// The command connection: the one kept from the last command, or a new one.
    pub(crate) async fn command(&self) -> Result<Command, MailError> {
        let store = self.store()?;
        let mut slot = Arc::clone(&self.command).lock_owned().await;
        let session = match slot.take() {
            Some(session) => session,
            None => self.connect().await?,
        };
        Ok(Command { slot, session, store })
    }

    /// Syncs every folder now ([`sync::sync_account`]), started by `trigger`, and notes the outcome
    /// at the account.
    async fn sync_now(&self, trigger: MailSyncTrigger) -> Result<(), MailError> {
        let result = sync::sync_account(self, trigger).await;
        match &result {
            Ok(()) => self.note_synced(),
            Err(err) => self.note_failure(err),
        }
        result
    }

    /// The account as `accounts.list_accounts` lists it, with its [`MailView`] (task M2.8): what
    /// is stored for it, the open roles of the last folder sync and the mail part's state. The
    /// calendar part's state is the calendar service's; the core adds it when it joins both parts
    /// (`calendars` stays `None` here). Never the password.
    fn info(&self) -> AccountInfo {
        let status = self.status();
        let mail =
            ServiceState { last_sync: status.last_sync, problem: status.problem.clone(), sign_in: status.sign_in() };
        let view = MailView {
            address: self.config.address.clone(),
            sender_name: self.config.sender_name.clone(),
            imap: self.config.imap.clone(),
            smtp: self.config.smtp.clone(),
            caldav: self.config.caldav.clone(),
            settings: self.settings.clone(),
            open_roles: self.open_roles.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            mail,
            calendars: None,
            // In the account's form, also one written into `accounts.json` by hand.
            trusted_certificates: self
                .config
                .trusted_certificates
                .iter()
                .filter_map(|pin| torro_mail::account::certificate_fingerprint(pin))
                .collect(),
        };
        AccountInfo {
            id: self.account.id.clone(),
            kind: AccountKind::Mail.name().into(),
            label: self.config.address.clone(),
            state: AccountState::Connected {
                server: self.account.server.clone(),
                login_name: self.account.login_name.clone(),
                last_sync: status.last_sync,
                problem: status.problem,
            },
            collections: Vec::new(),
            scopes: None,
            mail: Some(view),
            ntfy: None,
            services: None,
        }
    }

    fn check(&self, now: DateTime<Utc>) -> AccountCheck {
        // Mail switched off: nothing to fix, an old entry may close.
        let health = if self.settings.services.mail { self.status().health(now) } else { Health::Fine };
        AccountCheck { account: self.account.id.clone(), label: self.config.address.clone(), health }
    }
}

/// The worker of one account: watches the inbox with `IDLE`, syncs all folders every
/// [`Timing::poll`], and after a failure waits longer each time ([`Timing::retry_first`] doubling
/// up to [`Timing::retry_max`]). A password the keychain does not give is read again quietly after
/// each such wait (issue #1030). A refused or missing password waits for the person
/// ([`Mailbox::resume`]): "Retry" once it worked ([`MailService::retry_sign_in`]), or the account
/// is replaced ([`MailService::restart`]).
async fn run(mailbox: Arc<Mailbox>) {
    let mut wait = mailbox.timing.retry_first;
    // The worker's first run is the start's; every later one, also after a failure, the schedule's.
    let mut trigger = MailSyncTrigger::Start;
    // The sign-in after a quiet read that failed ([`Mailbox::read_after_wait`]): handled as one of
    // `watch`, without signing in once more.
    let mut failed = None;
    loop {
        let err = match failed.take() {
            Some(err) => err,
            None => match watch(&mailbox, &mut wait, &mut trigger).await {
                Ok(never) => match never {},
                Err(err) => err,
            },
        };
        // The id, never a server text that could hold more: the log is not for contents.
        eprintln!("torroworkplace: mail sync of {} stopped: {}", mailbox.id(), err.log_code());
        mailbox.note_failure(&err);
        if matches!(err, MailError::Auth | MailError::NoPassword) {
            // Signing in again would only be refused again, and servers lock accounts after a
            // few refusals: wait for the person, who retries or connects the account anew.
            mailbox.resume.notified().await;
            mailbox.after_retry().await;
            wait = mailbox.timing.retry_first;
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = mailbox.resume.notified() => {}
        }
        wait = (wait * 2).min(mailbox.timing.retry_max);
        failed = mailbox.read_after_wait().await;
    }
}

/// The indexer of one account (issue #136): once the first sync is done, puts the texts of older
/// messages into the search index, [`sync::BACKFILL_BATCH`] at a time, newest first, one after the
/// other; with nothing left it looks again after [`Timing::poll`] (a sync may have stored more),
/// after a failure (offline, refused) it waits as the worker does. Each text takes the command
/// connection for one message, so commands and the sync never wait long for it.
async fn index(mailbox: Arc<Mailbox>) {
    let mut wait = mailbox.timing.retry_first;
    loop {
        if mailbox.status().last_sync.is_none() {
            tokio::time::sleep(mailbox.timing.retry_first).await;
            continue;
        }
        // Texts for the index first, then the senders still to check (issue #453).
        let step = match sync::backfill(&mailbox, sync::BACKFILL_BATCH, Utc::now()).await {
            Ok(0) => sync::check_senders(&mailbox, sync::BACKFILL_BATCH, Utc::now()).await,
            other => other,
        };
        match step {
            Ok(0) => tokio::time::sleep(mailbox.timing.poll).await,
            Ok(_) => wait = mailbox.timing.retry_first,
            Err(err) => {
                // The id and the code, never a server text: the log is not for contents.
                eprintln!("torroworkplace: mail indexing of {} paused: {}", mailbox.id(), err.log_code());
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(mailbox.timing.retry_max);
            }
        }
    }
}

/// Connects, syncs everything once, then waits in `IDLE` on the inbox until the connection fails.
/// The first sync of all folders is started by `trigger`, every one after it by the schedule.
async fn watch(mailbox: &Mailbox, wait: &mut Duration, trigger: &mut MailSyncTrigger) -> Result<Infallible, MailError> {
    // The first sync of a large mailbox takes a while; the IDLE connection is made afterwards, so
    // it never sits silent long enough for the server to drop it.
    let first = std::mem::replace(trigger, MailSyncTrigger::Scheduled);
    mailbox.sync_now(first).await?;
    let mut idle = mailbox.connect().await?;
    *wait = mailbox.timing.retry_first;
    let mut next_poll = Instant::now() + mailbox.timing.poll;
    // Opens the inbox on this connection and takes what arrived since the sync above, so nothing
    // that came in between waits for the next sync of all folders.
    sync::sync_inbox(&mut idle, mailbox).await?;
    loop {
        let until_poll = next_poll.saturating_duration_since(Instant::now());
        if until_poll.is_zero() {
            mailbox.sync_now(MailSyncTrigger::Scheduled).await?;
            next_poll = Instant::now() + mailbox.timing.poll;
            continue;
        }
        // Never longer than until the next sync of all folders, so the IDLE is never cut off (a
        // session whose command was dropped half-way cannot be used again).
        match idle.idle(until_poll.min(mailbox.timing.idle_max)).await? {
            IdleEvent::Changed => {
                sync::sync_inbox(&mut idle, mailbox).await?;
                mailbox.note_synced();
            }
            IdleEvent::Timeout => {}
        }
    }
}

/// An account with its worker and indexer; dropping it stops both.
struct Entry {
    mailbox: Arc<Mailbox>,
    worker: Option<JoinHandle<()>>,
    indexer: Option<JoinHandle<()>>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        for task in [&self.worker, &self.indexer].into_iter().flatten() {
            task.abort();
        }
    }
}

/// A mail account of `accounts.json` with its servers and what the keychain had for it.
type Stored = (Account, MailAccountConfig, Result<Option<Secret>, String>);

/// The mail accounts of the core. Built by [`MailService::system`]; nothing is read or sent before
/// [`MailService::start`].
pub struct MailService {
    pub(crate) images: super::images::ImageStore,
    /// `accounts.json`; `None` without a home directory, and then there are no mail accounts.
    accounts_file: Option<PathBuf>,
    secrets: Arc<dyn TokenStore>,
    /// `None` without a home directory: no store, so nothing is synced.
    dirs: Option<MailDirs>,
    connector: Connector,
    timing: Timing,
    /// In the order of `accounts.json`.
    entries: RwLock<Vec<Entry>>,
    /// The stored accounts were read (or could not be), so `entries` is all there is.
    loaded: AtomicBool,
    events: broadcast::Sender<MailChange>,
    /// One change of a mail account in `accounts.json` at a time: read, change, write.
    writing: Mutex<()>,
    /// The calendar service, which holds the calendar part of a mail account (task M2.7);
    /// [`MailService::with_calendars`]. `None` in the mail service's own tests.
    calendars: Option<Arc<PimService>>,
    /// The send journal and the kept Sent copies (task M3.3), opened on first use
    /// ([`MailService::outbox`]).
    outbox: tokio::sync::OnceCell<Arc<Outbox>>,
    /// Mail is turned off (task W.2): the accounts and their stores stay readable, but no worker
    /// fetches or indexes in the background.
    paused: Arc<AtomicBool>,
    /// Read the current component setting too: settings can change before set_paused's task runs.
    workflow_switch: Arc<StdMutex<Option<BackgroundSwitch>>>,
    pub(super) arrival_sorting: StdMutex<std::sync::Weak<super::inbox_feed::ArrivalSorting>>,
    pub(super) workflow_preparer: StdMutex<std::sync::Weak<super::inbox_feed::WorkflowPreparation>>,
    /// Legacy notification deciders share this lock. Durable work uses per-message claims below,
    /// never a global lock across a batch, IMAP, guard or optional model call.
    pub(super) arrival_classification: Mutex<()>,
    workflow_message_locks: StdMutex<WorkflowMessageLocks>,
    pub(super) workflow_wake: Notify,
    cache_workers: std::sync::Mutex<std::collections::HashSet<String>>,
    cache_jobs_lock: Mutex<()>,
    /// Where attachments are saved to (task M12.3, issue #290): `<data>/mail/save-targets.json`,
    /// beside the stores; none without a data directory.
    save_targets: super::save::SaveTargets,
    /// The mail filters (issue #339): `<data>/mail/filters.json`, beside the stores; none without a
    /// data directory.
    filters: super::filters::MailFilters,
    /// The last statistics of each account (issue #395, `mail.account_stats`).
    stats: KeptStats,
    /// The sync state of each account's newest mailbox, by its id (issue #422, `mail.sync_status`),
    /// for the next mailbox of the account to take over what its runs did.
    progress: StdMutex<HashMap<String, Arc<SyncProgress>>>,
    /// Woken by every change of any account's [`SyncProgress`].
    progress_wake: Arc<Notify>,
    /// The logos of checked senders (issue #453), kept in `<cache>/sender-logos`, and the DKIM check
    /// that says whose they are; shared by every mailbox.
    logos: Arc<SenderLogos>,
    check: Arc<SenderCheck>,
    /// What Settings › Privacy says (issue #672): which hosts the HTML of a mail may load from
    /// (`external` of `mail.get_message`, saving as PDF or image). "Ask" with nobody on the list until
    /// [`MailService::set_privacy`].
    privacy: std::sync::RwLock<torro_core::privacy::Reader>,
}

/// The web the logos are fetched from: the system's, but never in tests, which must not reach the
/// network ([`MailService::with_sender_logos`] gives them their own).
#[cfg(not(test))]
fn logo_web() -> Arc<dyn LogoWeb> {
    Arc::new(super::logos::SystemWeb::new())
}

#[cfg(test)]
fn logo_web() -> Arc<dyn LogoWeb> {
    Arc::new(tests::NoWeb)
}

/// The DKIM check on the system's DNS; in tests one that asks no server.
#[cfg(not(test))]
fn sender_check() -> SenderCheck {
    SenderCheck::system()
}

#[cfg(test)]
fn sender_check() -> SenderCheck {
    SenderCheck::offline()
}

/// The last statistics of each mail account by its id (issue #395): what was counted, when the
/// counting began, and whether a new one runs in the background now. `mail.account_stats` answers
/// from here and counts anew when they are older than a minute; only in memory, never on disk.
pub type KeptStats =
    Arc<StdMutex<std::collections::HashMap<String, (torro_ipc::mail::MailAccountStats, DateTime<Utc>, bool)>>>;

struct CacheWorkerGuard {
    service: Arc<MailService>,
    account: String,
}

impl Drop for CacheWorkerGuard {
    fn drop(&mut self) {
        self.service.cache_workers.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.account);
    }
}

impl MailService {
    /// The service on the user's account list, keychain and data directory, as the daemon runs
    /// it. Reads and sends nothing yet.
    pub fn system() -> MailService {
        let accounts_file = account::accounts_file().ok();
        MailService::new(
            accounts_file,
            Arc::new(SystemTokens),
            MailDirs::for_workplace(),
            Connector::system(),
            SYSTEM_TIMING,
        )
    }

    fn new(
        accounts_file: Option<PathBuf>,
        secrets: Arc<dyn TokenStore>,
        dirs: Option<MailDirs>,
        connector: Connector,
        timing: Timing,
    ) -> MailService {
        let save_targets =
            super::save::SaveTargets::at(dirs.as_ref().map(|dirs| dirs.data.join(super::save::FILE_NAME)));
        let filters =
            super::filters::MailFilters::at(dirs.as_ref().map(|dirs| dirs.data.join(super::filters::FILE_NAME)));
        let dirs_logos = dirs.as_ref().map(|dirs| dirs.logos.clone());
        MailService {
            images: super::images::ImageStore::default(),
            accounts_file,
            secrets,
            dirs,
            connector,
            timing,
            entries: RwLock::new(Vec::new()),
            loaded: AtomicBool::new(false),
            events: broadcast::channel(EVENTS).0,
            writing: Mutex::new(()),
            calendars: None,
            outbox: tokio::sync::OnceCell::new(),
            paused: Arc::new(AtomicBool::new(false)),
            workflow_switch: Arc::new(StdMutex::new(None)),
            arrival_sorting: StdMutex::default(),
            workflow_preparer: StdMutex::default(),
            arrival_classification: Mutex::new(()),
            workflow_message_locks: StdMutex::default(),
            workflow_wake: Notify::new(),
            cache_workers: std::sync::Mutex::new(std::collections::HashSet::new()),
            cache_jobs_lock: Mutex::new(()),
            save_targets,
            filters,
            stats: Arc::default(),
            progress: StdMutex::default(),
            progress_wake: Arc::new(Notify::new()),
            logos: Arc::new(SenderLogos::new(dirs_logos, logo_web())),
            check: Arc::new(sender_check()),
            privacy: std::sync::RwLock::new(Arc::new(torro_core::privacy::Privacy::default)),
        }
    }

    /// The logos of checked senders (issue #453).
    pub fn sender_logos(&self) -> &SenderLogos {
        &self.logos
    }

    /// Sets what says whether "Logos of known senders" is on (`mail_sender_logos`); without it they
    /// are on. Off, mail is neither checked nor its logo fetched or handed out.
    pub fn set_logo_switch(&self, switch: LogoSwitch) {
        self.logos.set_switch(switch);
    }

    /// Sets what says what loads from other providers (`privacy` of the settings, issue #672).
    pub fn set_privacy(&self, reader: torro_core::privacy::Reader) {
        *self.privacy.write().unwrap_or_else(PoisonError::into_inner) = reader;
    }

    /// What Settings › Privacy says now.
    pub fn privacy(&self) -> torro_core::privacy::Privacy {
        let reader = Arc::clone(&self.privacy.read().unwrap_or_else(PoisonError::into_inner));
        reader()
    }

    /// This service with its own logos and DKIM check, for tests. Before the first mailbox opens.
    #[cfg(test)]
    pub fn with_sender_logos(mut self, logos: Arc<SenderLogos>, check: Arc<SenderCheck>) -> MailService {
        self.logos = logos;
        self.check = check;
        self
    }

    /// The last statistics of each account ([`KeptStats`]).
    pub fn kept_stats(&self) -> KeptStats {
        Arc::clone(&self.stats)
    }

    /// Notes whether mail is turned off (task W.2) before [`MailService::start`]: the workers then
    /// start only while it is on.
    pub fn pause_from_start(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    pub(crate) fn set_workflow_switch(&self, switch: BackgroundSwitch) {
        *self.workflow_switch.lock().unwrap_or_else(PoisonError::into_inner) = Some(switch);
    }

    pub(crate) fn workflow_preparation_on(&self) -> bool {
        !self.paused.load(Ordering::Acquire)
            && self.workflow_switch.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_none_or(|on| on())
    }

    pub(super) fn workflow_preparation_gate(&self) -> BackgroundSwitch {
        let (paused, switch) = (Arc::clone(&self.paused), Arc::clone(&self.workflow_switch));
        Arc::new(move || {
            !paused.load(Ordering::Acquire)
                && switch.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_none_or(|on| on())
        })
    }

    pub(super) async fn workflow_preparation_allowed(&self, account: &str) -> bool {
        if !self.workflow_preparation_on() {
            return false;
        }
        let on = self
            .entries
            .read()
            .await
            .iter()
            .any(|entry| entry.mailbox.id() == account && entry.mailbox.settings.services.mail);
        on && self.workflow_preparation_on()
    }

    /// Cancelling an in-flight model/preparation future leaves its durable wait untouched.
    pub(crate) async fn while_workflow_on<T>(&self, account: &str, work: impl Future<Output = T>) -> Option<T> {
        if !self.workflow_preparation_allowed(account).await {
            return None;
        }
        tokio::pin!(work);
        let mut check = tokio::time::interval(Duration::from_millis(20));
        loop {
            tokio::select! {
                result = &mut work => return self.workflow_preparation_allowed(account).await.then_some(result),
                _ = check.tick() => if !self.workflow_preparation_allowed(account).await { return None; },
            }
        }
    }

    pub(crate) async fn lock_arrival_classification(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.arrival_classification.lock().await
    }

    /// A busy message is skipped rather than queueing an unbounded number of waiting tasks.
    /// Weak entries disappear with the last in-flight claim; other accounts/messages never wait.
    pub(super) fn claim_workflow_message(
        &self,
        account: &str,
        message: &str,
    ) -> Option<tokio::sync::OwnedMutexGuard<()>> {
        let lock = {
            let mut locks = self.workflow_message_locks.lock().unwrap_or_else(PoisonError::into_inner);
            locks.retain(|_, lock| lock.strong_count() > 0);
            let entry = locks.entry((account.to_string(), message.to_string())).or_default();
            match entry.upgrade() {
                Some(lock) => lock,
                None => {
                    let lock = Arc::new(Mutex::new(()));
                    *entry = Arc::downgrade(&lock);
                    lock
                }
            }
        };
        lock.try_lock_owned().ok()
    }

    pub(crate) fn durable_classifier_on(&self) -> bool {
        self.workflow_preparer.lock().unwrap_or_else(PoisonError::into_inner).upgrade().is_some()
    }

    pub(crate) async fn is_workflow_delivery(&self, account: &str, message: &str) -> Result<bool, MailError> {
        let store = self.store(account).await?;
        let id = message.to_string();
        Ok(store.run(move |store| store.workflow_delivery(&id)).await?)
    }

    /// Mail was turned off or on (task W.2): the workers stop, or start again. Nothing happens when
    /// it stays as it was. The accounts are opened anew, so requests keep answering throughout.
    pub async fn set_paused(&self, paused: bool) {
        if self.paused.swap(paused, Ordering::AcqRel) == paused {
            return;
        }
        // Dropping the entries stops their workers; reloading opens them as `paused` says.
        self.entries.write().await.clear();
        self.reload().await;
    }

    /// A service without account list, keychain or data directory, for the cores of tests that
    /// bring no mail service of their own: it knows no account, cannot store one
    /// ([`MailService::stored_accounts`] fails first, before any server is asked) and connects
    /// nowhere.
    pub fn without_home() -> MailService {
        MailService::new(None, Arc::new(NoKeychain), None, Connector::nowhere(), SYSTEM_TIMING)
    }

    /// This service with the calendar service `calendars`, which holds the calendar part of a mail
    /// account (task M2.7): its health joins the account's one check
    /// ([`MailService::account_checks`]).
    pub fn with_calendars(mut self, calendars: Arc<PimService>) -> MailService {
        self.calendars = Some(calendars);
        self
    }

    /// Loads the mail accounts and starts their workers ([`MailService::reload`]), files the Sent
    /// copies still waiting now and every minute ([`send::keep_copying`], task M3.3), and deletes
    /// fetched attachments older than a day and stores of removed accounts now and every hour. The
    /// core calls it once.
    pub fn start(self: &Arc<Self>) {
        let service = Arc::clone(self);
        tokio::spawn(async move {
            service.reload_asking().await;
            tokio::spawn(send::keep_copying(Arc::clone(&service)));
            let Some(dirs) = service.dirs.clone() else { return };
            let cache = AttachmentCache::new(&dirs);
            loop {
                service.remove_unknown_stores(&dirs).await;
                let mut retention = Vec::new();
                let mut limited = Vec::new();
                for (account, store) in service.stores(Reach::Suite).await {
                    if let Ok(policy) = store.run(|store| store.cache_policy()).await {
                        retention.push((account.clone(), policy.attachment_retention_days));
                        if policy.mode == MailCacheMode::MaxSize
                            && let Some(bytes) = policy.max_local_mb.and_then(|mb| mb.checked_mul(1024 * 1024))
                        {
                            limited.push((account, bytes, store));
                        }
                    }
                }
                let purge = cache.clone();
                match tokio::task::spawn_blocking(move || purge.purge_with_retention(&retention)).await {
                    Ok(Ok(_)) => {}
                    Ok(Err(err)) => eprintln!("torroworkplace: cannot clean up mail attachments: {err}"),
                    Err(err) => eprintln!("torroworkplace: cannot clean up mail attachments: {err}"),
                }
                for (account, bytes, store) in limited {
                    let trim = cache.clone();
                    let result = tokio::task::spawn_blocking(move || trim.trim_account_to_bytes(&account, bytes)).await;
                    if let Ok(Err(err)) = result {
                        eprintln!("torroworkplace: cannot limit mail attachments: {err}");
                    }
                    if let Err(err) = store.run(|store| store.prune_bodies(Utc::now())).await {
                        eprintln!("torroworkplace: cannot prune offline mail texts: {err}");
                    }
                }
                tokio::time::sleep(PURGE_EVERY).await;
            }
        });
    }

    /// Reads the mail accounts of `accounts.json` anew and brings the workers in line: a new
    /// account is opened and synced, an unchanged one (same account and password) keeps running,
    /// a changed one (servers, login, settings, password) starts over, a removed one is stopped.
    /// Its store stays on disk; deleting it is for whoever removes the account
    /// (`MailStore::remove`, task M2.7). Call it after an account was connected, changed or
    /// removed. An unreadable `accounts.json` keeps what runs.
    ///
    /// The passwords are read quietly (issue #1030, [`TokenStore::get_quietly`]): no keychain
    /// prompt, and a password that cannot be read never stops an account that runs, which keeps the
    /// one it has. Only the start may ask ([`MailService::start`]).
    pub async fn reload(&self) {
        self.reload_with(false).await;
    }

    /// [`MailService::reload`] where the keychain may ask the person, for the core's start: as the
    /// calendar and the other accounts read theirs then, macOS asks once for all of them.
    async fn reload_asking(&self) {
        self.reload_with(true).await;
    }

    async fn reload_with(&self, asking: bool) {
        let stored = match self.read_accounts(asking).await {
            Ok(stored) => stored,
            Err(err) => {
                eprintln!("torroworkplace: cannot read the mail accounts: {err}");
                self.loaded.store(true, Ordering::Release);
                return;
            }
        };
        let mut entries = self.entries.write().await;
        let mut kept: Vec<Entry> = Vec::new();
        for (account, config, secret) in stored {
            // The id and the code, never the keychain's words: they could name more, and a quiet read
            // that fails comes with every reload.
            if secret.is_err() {
                eprintln!(
                    "torroworkplace: cannot read the password of {}: {}",
                    account.id,
                    MailError::Keychain.log_code()
                );
            }
            let password = match Password::read(secret) {
                // A read that failed keeps the password the account has (issue #1030).
                Password::Unreadable => entries
                    .iter()
                    .find(|entry| entry.mailbox.id() == account.id)
                    .map_or(Password::Unreadable, |entry| entry.mailbox.password_state()),
                read => read,
            };
            let same = entries
                .iter()
                .position(|entry| entry.mailbox.account == account && entry.mailbox.password_state() == password);
            match same {
                Some(at) => kept.push(entries.remove(at)),
                None => kept.push(self.open(account, config, password).await),
            }
        }
        // What is left was removed or changed; dropping stops its worker.
        *entries = kept;
        // Where the sync of an account no longer listed stood goes with it: added again, it starts
        // afresh.
        self.progress
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|id, _| entries.iter().any(|entry| entry.mailbox.id() == id));
        let refresh_logos = !self.paused.load(Ordering::Acquire) && entries.iter().any(|entry| entry.mailbox.syncs());
        drop(entries);
        if refresh_logos {
            self.logos.refresh_cached(Utc::now());
        }
        self.loaded.store(true, Ordering::Release);
        // An account that came or went changes what a waiting `mail.sync_status` sees.
        self.progress_wake.notify_waiters();
    }

    /// The mail accounts of `accounts.json` and their passwords, read on the keychain's thread;
    /// quietly unless `asking` ([`TokenStore::get_quietly`]).
    async fn read_accounts(&self, asking: bool) -> Result<Vec<Stored>, String> {
        let Some(path) = self.accounts_file.clone() else { return Ok(Vec::new()) };
        let secrets = Arc::clone(&self.secrets);
        keychain(move || {
            let accounts = account::load_from(&path).map_err(|err| err.to_string())?;
            Ok(accounts
                .into_iter()
                .filter(|account| account.kind == AccountKind::Mail)
                // Its secret would be a client's key, which must never go to a server.
                .filter(|account| !crate::clients::is_client_keychain_account(&account.id))
                .filter_map(|account| {
                    // A mail account without servers cannot be synced; it is none.
                    let config = account.mail.clone()?;
                    let secret = if asking { secrets.get(&account) } else { secrets.get_quietly(&account) };
                    Some((account, config, secret))
                })
                .collect())
        })
        .await
    }

    /// The entry of a newly read account: its store opened and its worker started when it syncs.
    async fn open(&self, account: Account, config: MailAccountConfig, password: Password) -> Entry {
        let mailbox = Arc::new(self.mailbox(account, config, password).await);
        // Mail turned off (task W.2): the account is there, nothing runs for it.
        let runs = mailbox.syncs() && !self.paused.load(Ordering::Acquire);
        let worker = runs.then(|| tokio::spawn(run(Arc::clone(&mailbox))));
        let indexer = (runs && self.timing.index).then(|| tokio::spawn(index(Arc::clone(&mailbox))));
        Entry { mailbox, worker, indexer }
    }

    async fn mailbox(&self, account: Account, config: MailAccountConfig, password: Password) -> Mailbox {
        let progress = self.progress_of(&account.id);
        let settings = account.mail_settings.clone().unwrap_or_default();
        let mut status = Status::default();
        let store = match (&self.dirs, settings.services.mail) {
            (_, false) => None,
            (None, true) => {
                status.problem = Some(tr("No home directory, so mail cannot be kept on this device.").into());
                None
            }
            (Some(dirs), true) => {
                let (dirs, id) = (dirs.clone(), account.id.clone());
                match tokio::task::spawn_blocking(move || MailStore::open(&dirs, &id)).await {
                    Ok(Ok(store)) => Some(SharedStore::new(store)),
                    Ok(Err(err)) => {
                        eprintln!("torroworkplace: cannot open the mail store of {}: {err}", account.id);
                        status.failed(&MailError::Store(err), Utc::now());
                        None
                    }
                    Err(err) => {
                        eprintln!("torroworkplace: cannot open the mail store of {}: {err}", account.id);
                        let failed = MailStoreError::Io(io::Error::other(err.to_string()));
                        status.failed(&MailError::Store(failed), Utc::now());
                        None
                    }
                }
            }
        };
        if settings.services.mail {
            match password {
                Password::Known(_) => {}
                Password::Missing => status.failed(&MailError::NoPassword, Utc::now()),
                Password::Unreadable => status.failed(&MailError::Keychain, Utc::now()),
            }
        }
        Mailbox {
            account,
            config,
            settings,
            password: StdMutex::new(password),
            secrets: Arc::clone(&self.secrets),
            trying: Mutex::new(()),
            retrying: Mutex::new(()),
            store,
            attachment_cache: self.dirs.as_ref().map(AttachmentCache::new),
            status: StdMutex::new(status),
            command: Arc::new(Mutex::new(None)),
            sync_lock: Mutex::new(()),
            underway: Arc::default(),
            resume: Notify::new(),
            inbox: StdMutex::new("INBOX".to_string()),
            open_roles: StdMutex::new(Vec::new()),
            indexing: AtomicBool::new(false),
            progress,
            events: self.events.clone(),
            connector: self.connector.clone(),
            timing: self.timing,
            logos: Arc::clone(&self.logos),
            check: Arc::clone(&self.check),
        }
    }

    /// New changes of every account from now on ([`MailChange`]). A subscriber that falls more
    /// than 256 changes behind gets `RecvError::Lagged` and should read what it needs from the
    /// store again.
    #[allow(dead_code, reason = "used from the inbox's mail source, task E4.1")]
    pub fn subscribe(&self) -> broadcast::Receiver<MailChange> {
        self.events.subscribe()
    }

    /// Sends `change` to the subscribers, unless it is empty: for what a mail command did itself,
    /// which no sync reports (issue #205: a message moved out of the inbox, whose store row moved
    /// with it). Nobody listening is fine.
    pub(crate) fn announce(&self, change: MailChange) {
        if !change.is_empty() {
            let _ = self.events.send(change);
        }
    }

    /// The stored accounts were read ([`MailService::start`]), or could not be: until then
    /// [`MailService::infos`] is empty although accounts may exist.
    pub fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Acquire)
    }

    /// The mail accounts as `accounts.list_accounts` lists them, never with their passwords: for
    /// a client only those its rights reach (`Rights::reaches_mail_account`); the others behave as
    /// if they did not exist. Mail accounts have no collections here; each has its [`MailView`]
    /// (task M2.8), answered from memory without asking a server.
    pub async fn infos(&self, reach: Reach<'_>) -> Vec<AccountInfo> {
        self.entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.within(reach))
            .map(|entry| entry.mailbox.info())
            .collect()
    }

    /// How every mail account stands for the inbox at `now` (task E2.1,
    /// [`crate::inbox::tend_suite`]); `None` until the stored accounts were read. An account that
    /// syncs calendars too has one check for both parts (task M2.7, [`joined`]): the calendar
    /// service leaves it out of its own checks (`PimService::account_checks`).
    pub async fn account_checks(&self, now: DateTime<Utc>) -> Option<Vec<AccountCheck>> {
        if !self.loaded.load(Ordering::Acquire) {
            return None;
        }
        let mut checks: Vec<AccountCheck> =
            self.entries.read().await.iter().map(|entry| entry.mailbox.check(now)).collect();
        if let Some(calendars) = &self.calendars {
            for check in &mut checks {
                if let Some(health) = calendars.calendar_health(&check.account, now).await {
                    check.health = joined(check.health, health);
                }
            }
        }
        Some(checks)
    }

    /// Checks a sign-in of a mail account before anything is stored (`accounts.connect_mail`,
    /// task M2.7): the IMAP host is resolved ([`MailService::check_host`], and the sign-in goes to
    /// the addresses found, task M2.7b), IMAP takes `login` and `password`, and its folders are
    /// listed with the person's picks `chosen`; then the same for SMTP, signing in without sending
    /// anything. A refused IMAP sign-in stops there, so a server that locks accounts after a few
    /// refusals is asked once.
    ///
    /// Both servers trust the system's certificates and `config.trusted_certificates` (issue #284:
    /// the core passes the account's stored ones plus those the person just confirmed). A server
    /// with any other certificate is [`SignInError::Untrusted`] with its fingerprint, before the
    /// password went to it. Answers with the roles the server leaves open (two candidate folders
    /// with mail, `accounts.update_mail_account` picks one) and the trusted certificates IMAP and
    /// SMTP actually showed ([`SignedIn::pinned`]), so only those are kept.
    ///
    /// Listing the folders may create a missing drafts or sent folder on the server, as every sync
    /// does (`folders::discover`). Nothing is stored here, and no error holds the password or a
    /// server's words.
    pub async fn check_sign_in(
        &self,
        config: &MailAccountConfig,
        login: &str,
        password: &Secret,
        chosen: &BTreeMap<Role, String>,
    ) -> Result<SignedIn, SignInError> {
        let imap = &config.imap;
        let addresses = self.check_host(Service::Imap, &imap.host, imap.port).await?;
        let trust = self.connector.trust_for(&config.trusted_certificates);
        let mut session =
            Session::connect_to(&addresses, imap, login, password, &trust).await.map_err(SignInError::imap)?;
        let mut pinned: Vec<Fingerprint> = session.pinned_certificate().into_iter().collect();
        let listed = folders::discover(&mut session, chosen).await.map_err(SignInError::imap)?;
        // Only to be polite: the sign-in was checked.
        let _ = session.logout().await;
        let smtp = self.connector.check_smtp(&config.smtp, login, password, &config.trusted_certificates).await?;
        pinned.extend(smtp.filter(|pin| !pinned.contains(pin)));
        Ok(SignedIn { open_roles: listed.open.into_iter().map(|open| open.role).collect(), pinned })
    }

    /// The addresses `host` (of `service`) resolves to, as before every connection of this
    /// service (task M2.7b): connect to them and nowhere else (`Session::connect_to`), the host
    /// name only for TLS. Every address is allowed in the core (issue #284);
    /// [`SignInError::NotPublic`] only without a home directory, [`SignInError::Offline`] when the
    /// name cannot be resolved.
    pub async fn check_host(&self, service: Service, host: &str, port: u16) -> Result<Vec<SocketAddr>, SignInError> {
        self.connector.addresses(host, port).await.map_err(|err| SignInError::host(service, err))
    }

    /// Whether `host` at `port` resolves to at least one address on the public internet
    /// (`torro_pim_caldav::discover::is_public`): `Response::UntrustedCertificate` then warns the
    /// person clearly (issue #284). A name that cannot be resolved counts as public, so the warning
    /// is shown rather than left out.
    pub async fn has_public_address(&self, host: &str, port: u16) -> bool {
        match self.connector.resolve(host, port).await {
            Ok(found) if !found.is_empty() => found.iter().any(|address| is_public(address.ip())),
            _ => true,
        }
    }

    /// What a server of an account with the trusted certificates `pins` is checked against: the
    /// service's trust (the system's in the core) plus exactly those certificates (issue #284).
    /// For the CalDAV address of a mail account, which the core checks itself.
    pub fn trust_for(&self, pins: &[String]) -> Trust {
        self.connector.trust_for(pins)
    }

    /// Every account of `accounts.json`, of every kind, as connecting and changing a mail account
    /// need them (task M2.7: the account to connect again, the CalDAV account of the same sign-in
    /// to take over). An error without a home directory, so nothing is checked that could not be
    /// stored.
    pub async fn stored_accounts(&self) -> Result<Vec<Account>, String> {
        let path = self
            .accounts_file
            .clone()
            .ok_or_else(|| tr("No home directory, so the account cannot be stored.").to_string())?;
        keychain(move || account::load_from(&path).map_err(|err| err.to_string())).await
    }

    /// Stores the mail account `account` with `password` (task M2.7,
    /// [`crate::account::store_taking_over`]): the password in the keychain under its id, the
    /// account in `accounts.json` in place of the one with the same id (servers and password
    /// replaced, settings as `account` brings them) or at the end, and `replaces`, the CalDAV
    /// account of the same sign-in, out of the list in the same write and its password out of the
    /// keychain. Does not start the account: [`MailService::restart`]. Errors never hold the
    /// password.
    pub async fn save_account(
        &self,
        account: &Account,
        password: &Secret,
        replaces: Option<&Account>,
    ) -> Result<(), String> {
        let _writing = self.writing.lock().await;
        let (file, secrets) = (self.accounts_file.clone(), Arc::clone(&self.secrets));
        let (account, password, replaces) = (account.clone(), password.clone(), replaces.cloned());
        keychain(move || {
            crate::account::store_taking_over(file.as_deref(), &*secrets, &account, &password, replaces.as_ref())
        })
        .await
    }

    /// Starts the account `id` anew from `accounts.json` after it was connected (task M2.7), also
    /// when nothing about it changed: a password refused earlier is tried again, which
    /// [`MailService::reload`] alone never does. The other accounts are reloaded as usual.
    pub async fn restart(&self, id: &str) {
        self.entries.write().await.retain(|entry| entry.mailbox.id() != id);
        self.reload().await;
    }

    /// "Retry" at the mail account `id` (`accounts.retry_mail_sign_in`, issue #1030): one try of its
    /// sign-in, never more, so no server locks the account for repeated tries.
    ///
    /// - Without a password (unreadable or missing) the keychain is read once, where the system may
    ///   ask the person (on macOS: "Always Allow"). Read, every other account waiting for the
    ///   keychain goes on at once (on macOS they share one entry); this one signs in once, so its
    ///   trouble is over with the answer, and an account that had none starts anew
    ///   ([`MailService::restart`]).
    /// - With a password it signs in once ([`Mailbox::sign_in_once`]), past a refusal noted before.
    ///
    /// `Ok` when the password could be read or the server took it; the mail is fetched in the
    /// background then. A failure keeps the account's trouble, also when the server cannot be reached;
    /// only one that met the trouble once more notes the time of the try
    /// ([`SignInProblem::last_attempt`], [`Status::tried`]). Whether the account shows how the try
    /// ended goes with the error ([`RetryError::shown`]). Errors:
    /// [`MailError::NotFound`] for an unknown account, one whose mail is off or one `reach` does not
    /// see; [`MailError::Busy`] while another "Retry" of the account runs (a try of the worker is waited
    /// for, [`Mailbox::trying`]); [`MailError::Keychain`],
    /// [`MailError::NoPassword`], [`MailError::Auth`] and the others of connecting.
    pub async fn retry_sign_in(&self, id: &str, reach: Reach<'_>) -> Result<(), RetryError> {
        let mailbox = self.mailbox_of(id).await?;
        if !mailbox.within(reach) {
            return Err(MailError::NotFound.into());
        }
        let Ok(_retrying) = mailbox.retrying.try_lock() else { return Err(MailError::Busy.into()) };
        // The worker's quiet read and its sign-in, or another login, may run: the click goes on after
        // them, with what they found, and is no `busy` (nobody else clicked). From here on nothing else
        // signs in with the password until this try has the server's verdict.
        let _trying = mailbox.trying.lock().await;
        let before = mailbox.trouble();
        let shown_before = mailbox.sign_in_problem();
        let tried = match mailbox.password_state() {
            Password::Known(password) => mailbox.sign_in_once(&password).await,
            Password::Missing | Password::Unreadable => self.read_password_asking(&mailbox).await,
        };
        match tried {
            Ok(()) => {
                mailbox.forget_attempt();
                Ok(())
            }
            Err(error) => {
                mailbox.note_attempt(before, &error, Utc::now());
                Err(RetryError { shown: shows_try(shown_before.as_ref(), mailbox.sign_in_problem().as_ref()), error })
            }
        }
    }

    /// Reads the password of `mailbox` where the keychain may ask (issue #1030), and lets every
    /// account that waits for the keychain go on once it was read.
    async fn read_password_asking(&self, mailbox: &Arc<Mailbox>) -> Result<(), MailError> {
        let (secrets, account) = (Arc::clone(&self.secrets), mailbox.account.clone());
        let secret = match keychain(move || secrets.get(&account)).await {
            Ok(Some(secret)) => secret,
            Ok(None) => {
                mailbox.set_password(Password::Missing);
                mailbox.note_failure(&MailError::NoPassword);
                return Err(MailError::NoPassword);
            }
            // The id, never the keychain's words.
            Err(_) => {
                eprintln!("torroworkplace: the password of {} cannot be read from the keychain", mailbox.id());
                return Err(MailError::Keychain);
            }
        };
        let had_none = mailbox.password_state() == Password::Missing;
        mailbox.set_password(Password::Known(secret.clone()));
        for entry in self.entries.read().await.iter() {
            if entry.mailbox.id() != mailbox.id() && entry.mailbox.password_state() == Password::Unreadable {
                entry.mailbox.resume.notify_one();
            }
        }
        // An account without a password has no worker: it starts anew, with the password read and
        // a fresh state.
        if had_none {
            self.restart(mailbox.id()).await;
            return Ok(());
        }
        // Signed in once here, so the trouble is over when the answer comes ([`Mailbox::sign_in_once`]);
        // the worker waits for this try and goes on after it.
        mailbox.sign_in_once(&secret).await
    }

    /// Changes the stored mail account `id` with `edit` (`accounts.update_mail_account`, task
    /// M2.7) and reloads ([`MailService::reload`]), answering with the account as stored. Read,
    /// changed and written under one lock, so two changes never undo each other. `Ok(None)` when no
    /// mail account has this id; nothing is written then.
    ///
    /// Settings only: an `edit` that touches the id, the servers or the login is refused (`Err`)
    /// and nothing is written, so no change of settings can steer the password elsewhere.
    pub async fn update(
        &self,
        id: &str,
        edit: impl FnOnce(&mut Account) + Send + 'static,
    ) -> Result<Option<Account>, String> {
        let updated = {
            let _writing = self.writing.lock().await;
            let path = self
                .accounts_file
                .clone()
                .ok_or_else(|| tr("No home directory, so the account cannot be stored.").to_string())?;
            let id = id.to_string();
            keychain(move || {
                let mut accounts = account::load_from(&path).map_err(|err| err.to_string())?;
                let Some(stored) = accounts.iter_mut().find(|a| a.id == id && a.kind == AccountKind::Mail) else {
                    return Ok(None);
                };
                let before = stored.clone();
                edit(stored);
                if !same_sign_in(&before, stored) {
                    return Err("only the settings of a mail account can be changed this way".to_string());
                }
                let updated = stored.clone();
                account::save_to(&path, &accounts).map_err(|err| err.to_string())?;
                Ok(Some(updated))
            })
            .await?
        };
        if updated.is_some() {
            self.reload().await;
        }
        Ok(updated)
    }

    /// The roles the server of account `id` leaves open, each with its candidate folders, asked
    /// anew on the command connection without the person's picks (task M2.7):
    /// `accounts.update_mail_account` takes a pick only for one of these, and only one of its
    /// candidates. Errors as [`MailService::command`].
    ///
    /// Nothing is noted for the account's view here ([`Mailbox::note_folders`], task M2.8): this
    /// listing ignores the person's picks, so it would show picked roles as open again. The view
    /// takes what the folder sync lists with the picks.
    pub async fn open_roles(&self, id: &str) -> Result<Vec<OpenRole>, MailError> {
        let mut command = self.command(id).await?;
        let listed = folders::discover(command.session(), &BTreeMap::new()).await?;
        command.release();
        Ok(listed.open)
    }

    /// The password of `account` from the keychain, for its calendar part when its services
    /// changed (task M2.7). It stays inside the core.
    pub async fn password(&self, account: &Account) -> Result<Option<Secret>, String> {
        let (secrets, account) = (Arc::clone(&self.secrets), account.clone());
        keychain(move || secrets.get(&account)).await
    }

    /// Removes the mail account `id` (`accounts.remove_account`, task M2.7): its password from the
    /// keychain and its entry in `accounts.json` (the password first, [`crate::account::forget_in`]),
    /// then stops its sync, closes its store and deletes the store's files with `-wal` and `-shm`
    /// (`MailStore::remove`). Its calendar part is the calendar service's
    /// (`PimService::forget_mail_account`). An error stops at that step; what was done stays done.
    pub async fn remove(&self, id: &str) -> Result<(), String> {
        {
            let _writing = self.writing.lock().await;
            let (file, secrets, forget) = (self.accounts_file.clone(), Arc::clone(&self.secrets), id.to_string());
            keychain(move || crate::account::forget_in(file.as_deref(), &*secrets, &forget)).await?;
        }
        let entry = {
            let mut entries = self.entries.write().await;
            entries.iter().position(|entry| entry.mailbox.id() == id).map(|at| entries.remove(at))
        };
        let mut store = None;
        if let Some(mut entry) = entry {
            // The worker holds the store too: it must be gone before the file is deleted.
            if let Some(worker) = entry.worker.take() {
                worker.abort();
                let _ = worker.await;
            }
            store = entry.mailbox.store.clone();
            drop(entry);
        }
        // Its statistics go before its store: a count still running then keeps nothing.
        self.stats.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
        // And where its sync stood: a `mail.sync_status` waiting for it answers now, without it.
        self.progress.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
        self.progress_wake.notify_waiters();
        // Others may still hold it for a moment (the inbox feed, a running command).
        if let Some(store) = store {
            store.closed(Duration::from_secs(5)).await;
        }
        // And once more after it: a first count holds the store until it kept what it counted
        // (`mail.account_stats`), so whatever it kept is gone now as well.
        self.stats.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
        let Some(dirs) = self.dirs.clone() else { return Ok(()) };
        // Sent copies that wait for its Sent folder hold whole messages: they go too (task M3.3).
        if let Ok(outbox) = self.outbox().await {
            let account = id.to_string();
            let _ = tokio::task::spawn_blocking(move || outbox.forget_account(&account)).await;
        }
        let account = id.to_string();
        // The account is gone already (keychain, `accounts.json`); a store Windows still holds open
        // is deleted by the next clean-up ([`MailStore::remove_unknown`]), not left forever.
        match tokio::task::spawn_blocking(move || MailStore::remove(&dirs, &account)).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => eprintln!("torroworkplace: the mail store of {id} is deleted later: {err}"),
            Err(err) => eprintln!("torroworkplace: the mail store of {id} is deleted later: {err}"),
        }
        Ok(())
    }

    /// Deletes the stores of accounts no longer in `accounts.json` (task M2.7: one Windows kept open
    /// while its account was removed). Nothing is deleted when the accounts cannot be read.
    async fn remove_unknown_stores(&self, dirs: &MailDirs) {
        let Ok(stored) = self.read_accounts(false).await else { return };
        let accounts: Vec<String> = stored.into_iter().map(|(account, _, _)| account.id).collect();
        let dirs = dirs.clone();
        // An hour old at least: a store opened while the accounts were read is not touched.
        let min_age = PURGE_EVERY;
        match tokio::task::spawn_blocking(move || MailStore::remove_unknown(&dirs, &accounts, min_age)).await {
            Ok(Ok(_)) => {}
            Ok(Err(err)) => eprintln!("torroworkplace: cannot clean up old mail stores: {err}"),
            Err(err) => eprintln!("torroworkplace: cannot clean up old mail stores: {err}"),
        }
    }

    /// `reach` sees mail accounts whose mail is on, so `accounts.sync` has something to do here
    /// (also when they cannot be synced: then the sync answers why).
    pub async fn syncs_any(&self, reach: Reach<'_>) -> bool {
        self.entries
            .read()
            .await
            .iter()
            .any(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
    }

    /// Syncs every account whose mail is on and that `reach` sees, side by side (`accounts.sync`):
    /// all folders, as the worker does every five minutes. A client never starts the sync of an
    /// account its rights do not reach, nor hears of its failure. An account that fails keeps its
    /// cached mail and shows its problem; the others are synced anyway. Answers with the first
    /// failure: [`MailError::Auth`] for a refused password (without asking its server again),
    /// [`MailError::NoPassword`] when none is stored.
    pub async fn sync_all(&self, reach: Reach<'_>) -> Result<(), MailError> {
        let mailboxes: Vec<Arc<Mailbox>> = self
            .entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .map(|entry| Arc::clone(&entry.mailbox))
            .collect();
        let runs: Vec<JoinHandle<Result<(), MailError>>> = mailboxes
            .into_iter()
            .map(|mailbox| tokio::spawn(async move { mailbox.sync_now(MailSyncTrigger::Manual).await }))
            .collect();
        let mut first = None;
        for run in runs {
            let result =
                run.await.unwrap_or_else(|err| Err(MailError::Offline(format!("the sync task failed: {err}"))));
            if let Err(err) = result {
                first.get_or_insert(err);
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// The command connection of `account` for one command (tasks M3.1 to M3.3): the kept
    /// session, or a new one, signed in. Waits while another command or a step of the sync holds
    /// it. See [`Command`] for when to release it.
    ///
    /// Errors: [`MailError::NotFound`] for an unknown account or one whose mail is off;
    /// [`MailError::Auth`] when its password was refused (also earlier: nothing is sent then);
    /// [`MailError::NoPassword`], [`MailError::Offline`], [`MailError::NotPublic`],
    /// [`MailError::Untrusted`] when no connection could be made.
    pub async fn command(&self, account: &str) -> Result<Command, MailError> {
        self.command_boxed(account).await
    }

    fn command_boxed<'a>(
        &'a self,
        account: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Command, MailError>> + Send + 'a>> {
        // TLS/IMAP setup is large in debug builds. Construct it in a separate boxed frame so
        // nested approved commands do not reserve another copy on their runtime thread stack.
        Box::pin(async move { self.mailbox_of(account).await?.command().await })
    }

    /// A new signed-in session of `account` of its own, outside the command connection: for work
    /// that reads or writes for minutes or hours (a mail backup or restore, #267) and must not hold
    /// up the sync, reading and sending, which share [`MailService::command`]. Signed in exactly as
    /// the account's other connections (checked public addresses, the password from the core's
    /// keychain, which never leaves the core). The caller ends it with `Session::logout`.
    ///
    /// Errors as for [`MailService::command`].
    pub(crate) async fn own_session(&self, account: &str) -> Result<Session, MailError> {
        let mailbox = self.mailbox_of(account).await?;
        // Same rule as the command connection: an account whose store is not open is not used.
        mailbox.store()?;
        mailbox.connect().await
    }

    /// The store of `account`, to read the cached mail without a connection (task M3.1).
    /// [`MailError::NotFound`] for an unknown account or one whose mail is off.
    pub async fn store(&self, account: &str) -> Result<SharedStore, MailError> {
        self.mailbox_of(account).await?.store()
    }

    /// Notes a change of the flags of `uids` in `folder` of `account` until the guard is dropped, so
    /// the account's sync does not put back the server's old flags meanwhile ([`FlagsUnderway`]).
    /// [`MailError::NotFound`] as for [`MailService::store`].
    pub(crate) async fn hold_flags(&self, account: &str, folder: &str, uids: &[u32]) -> Result<FlagsHeld, MailError> {
        Ok(self.mailbox_of(account).await?.hold_flags(folder, uids))
    }

    pub async fn cache_policy(&self, account: &str) -> Result<MailCachePolicy, MailError> {
        Ok(self.store(account).await?.run(|store| store.cache_policy()).await?)
    }

    pub async fn cache_estimate(&self, account: &str, mode: MailCacheMode) -> Result<MailCacheEstimate, MailError> {
        Ok(self.store(account).await?.run(move |store| store.cache_estimate(mode)).await?)
    }

    pub async fn set_cache_policy(&self, policy: MailCachePolicy) -> Result<MailCachePolicy, MailError> {
        if policy.attachment_retention_days > 365 && policy.attachment_retention_days != u32::MAX {
            return Err(MailError::Store(MailStoreError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "attachment retention must be none, 1–365 days, or all",
            ))));
        }
        let valid_selection = match policy.mode {
            MailCacheMode::SinceDate => policy.since_date.as_deref().is_some_and(|date| {
                chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                    .is_ok_and(|parsed| parsed.format("%Y-%m-%d").to_string() == date)
            }),
            MailCacheMode::MaxSize => policy.max_local_mb.is_some_and(|mb| (1..=1_000_000).contains(&mb)),
            _ => true,
        };
        if !valid_selection {
            return Err(MailError::Store(MailStoreError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "offline policy needs a valid date or a size from 1 to 1000000 MiB",
            ))));
        }
        let store = self.store(&policy.account).await?;
        let mut policy = policy;
        policy.prefetch_attachments = false;
        let saved = policy.clone();
        store.run(move |store| store.set_cache_policy(&saved)).await?;
        if let Some(dirs) = &self.dirs {
            let limit = if policy.attachment_retention_days == 0 {
                Some(0)
            } else if policy.mode == MailCacheMode::MaxSize {
                policy.max_local_mb.and_then(|mb| mb.checked_mul(1024 * 1024))
            } else {
                None
            };
            if let Some(limit) = limit {
                let cache = AttachmentCache::new(dirs);
                let account = policy.account.clone();
                tokio::task::spawn_blocking(move || cache.trim_account_to_bytes(&account, limit))
                    .await
                    .map_err(|err| MailError::Store(MailStoreError::Io(io::Error::other(err))))??;
            }
        }
        if policy.mode == MailCacheMode::MaxSize {
            store.run(|store| store.prune_bodies(Utc::now())).await?;
        }
        Ok(policy)
    }

    pub async fn cache_job_status(&self, account: &str) -> Result<Option<MailCacheJob>, MailError> {
        let store = self.store(account).await?;
        let mut job = store.run(|store| store.cache_job()).await?;
        if let Some(held) = &mut job
            && held.state == MailCacheJobState::Running
        {
            let active = self.cache_workers.lock().unwrap_or_else(PoisonError::into_inner).contains(account);
            if !active {
                held.state = MailCacheJobState::Paused;
                let saved = held.clone();
                store.run(move |store| store.set_cache_job(&saved)).await?;
            }
        }
        Ok(job)
    }

    pub async fn start_cache_job(
        self: &Arc<Self>,
        account: &str,
        action: MailCacheAction,
    ) -> Result<MailCacheJob, MailError> {
        let _one = self.cache_jobs_lock.lock().await;
        let store = self.store(account).await?;
        if let Some(existing) = self.cache_job_status(account).await?
            && existing.state == MailCacheJobState::Running
        {
            return Ok(existing);
        }
        let policy = store.run(|store| store.cache_policy()).await?;
        let estimate = store.run(move |store| store.cache_estimate_for_policy(&policy)).await?;
        let total = match action {
            MailCacheAction::ApplyPolicy => estimate.bodies_to_fetch + estimate.bodies_to_remove,
            MailCacheAction::FetchMissingBodies => estimate.bodies_to_fetch,
            MailCacheAction::FetchAttachments => store.run(|store| store.attachment_message_count()).await?,
            MailCacheAction::CleanCache => estimate.bodies_to_remove,
            MailCacheAction::RebuildIndex => store.run(|store| store.reset_index()).await?,
        };
        let estimated_bytes = match action {
            MailCacheAction::ApplyPolicy => estimate.estimated_download_bytes + estimate.estimated_reclaim_bytes,
            MailCacheAction::FetchMissingBodies => estimate.estimated_download_bytes,
            MailCacheAction::FetchAttachments => total.saturating_mul(128 * 1024),
            MailCacheAction::CleanCache => estimate.estimated_reclaim_bytes,
            MailCacheAction::RebuildIndex => estimate.current_bodies.saturating_mul(16 * 1024),
        };
        let job = MailCacheJob {
            id: format!("cache:{}", super::random_hex(12)?),
            account: account.to_string(),
            action,
            state: MailCacheJobState::Running,
            total,
            processed: 0,
            cursor: None,
            estimated_bytes,
            error: None,
        };
        let saved = job.clone();
        store.run(move |store| store.set_cache_job(&saved)).await?;
        self.spawn_cache_worker(account);
        Ok(job)
    }

    pub async fn control_cache_job(
        self: &Arc<Self>,
        account: &str,
        id: &str,
        resume: bool,
    ) -> Result<Option<MailCacheJob>, MailError> {
        let _one = self.cache_jobs_lock.lock().await;
        let store = self.store(account).await?;
        let Some(mut job) = self.cache_job_status(account).await? else { return Ok(None) };
        if job.id != id {
            return Ok(None);
        }
        if resume && job.state != MailCacheJobState::Complete {
            job.state = MailCacheJobState::Running;
            job.error = None;
        } else if !resume && job.state == MailCacheJobState::Running {
            job.state = MailCacheJobState::Paused;
        }
        let saved = job.clone();
        store.run(move |store| store.set_cache_job(&saved)).await?;
        if resume && job.state == MailCacheJobState::Running {
            self.spawn_cache_worker(account);
        }
        Ok(Some(job))
    }

    fn spawn_cache_worker(self: &Arc<Self>, account: &str) {
        let mut active = self.cache_workers.lock().unwrap_or_else(PoisonError::into_inner);
        if !active.insert(account.to_string()) {
            return;
        }
        let service = Arc::clone(self);
        let account = account.to_string();
        tokio::spawn(async move {
            let guard = CacheWorkerGuard { service: Arc::clone(&service), account: account.clone() };
            service.run_cache_job(&account).await;
            drop(guard);
            if let Ok(store) = service.store(&account).await
                && let Ok(Some(job)) = store.run(|store| store.cache_job()).await
                && job.state == MailCacheJobState::Running
            {
                service.spawn_cache_worker(&account);
            }
        });
    }

    async fn run_cache_job(&self, account: &str) {
        let Ok(mailbox) = self.mailbox_of(account).await else { return };
        let Ok(store) = mailbox.store() else { return };
        loop {
            let Ok(Some(mut job)) = store.run(|store| store.cache_job()).await else { return };
            if job.state != MailCacheJobState::Running {
                return;
            }
            let original = job.clone();
            let result: Result<bool, MailError> = match job.action {
                MailCacheAction::ApplyPolicy => {
                    let policy = match store.run(|store| store.cache_policy()).await {
                        Ok(policy) => policy,
                        Err(err) => {
                            self.fail_cache_job(&store, original, job, err.into()).await;
                            return;
                        }
                    };
                    match store.run(move |store| store.prune_bodies_for_policy(&policy, Utc::now(), 100)).await {
                        Ok(count) if count > 0 => {
                            job.processed += count as u64;
                            Ok(true)
                        }
                        Ok(_) => {
                            let policy = match store.run(|store| store.cache_policy()).await {
                                Ok(policy) => policy,
                                Err(err) => {
                                    self.fail_cache_job(&store, original, job, err.into()).await;
                                    return;
                                }
                            };
                            match store
                                .run(move |store| store.cached_body_missing_for_policy(job.cursor, &policy, 1))
                                .await
                            {
                                Ok(rows) => match rows.into_iter().next() {
                                    Some((cursor, place)) => sync::cache_body(&mailbox, &place).await.map(|_| {
                                        job.cursor = Some(cursor);
                                        job.processed += 1;
                                        true
                                    }),
                                    None => Ok(false),
                                },
                                Err(err) => Err(err.into()),
                            }
                        }
                        Err(err) => Err(err.into()),
                    }
                }
                MailCacheAction::CleanCache => {
                    let policy = match store.run(|store| store.cache_policy()).await {
                        Ok(policy) => policy,
                        Err(err) => {
                            self.fail_cache_job(&store, original, job, err.into()).await;
                            return;
                        }
                    };
                    store
                        .run(move |store| store.prune_bodies_for_policy(&policy, Utc::now(), 100))
                        .await
                        .map(|count| {
                            job.processed += count as u64;
                            count > 0
                        })
                        .map_err(Into::into)
                }
                MailCacheAction::RebuildIndex => {
                    sync::backfill(&mailbox, sync::BACKFILL_BATCH, Utc::now()).await.map(|count| {
                        job.processed += count as u64;
                        count > 0
                    })
                }
                MailCacheAction::FetchMissingBodies => {
                    let policy = match store.run(|store| store.cache_policy()).await {
                        Ok(policy) => policy,
                        Err(err) => {
                            self.fail_cache_job(&store, original, job, err.into()).await;
                            return;
                        }
                    };
                    match store.run(move |store| store.cached_body_missing_for_policy(job.cursor, &policy, 1)).await {
                        Ok(rows) => match rows.into_iter().next() {
                            Some((cursor, place)) => sync::cache_body(&mailbox, &place).await.map(|_| {
                                job.cursor = Some(cursor);
                                job.processed += 1;
                                true
                            }),
                            None => Ok(false),
                        },
                        Err(err) => Err(err.into()),
                    }
                }
                MailCacheAction::FetchAttachments => {
                    match store.run(move |store| store.attachment_messages(job.cursor, 1)).await {
                        Ok(rows) => match rows.into_iter().next() {
                            Some((cursor, place)) => {
                                sync::prefetch_message_attachments(&mailbox, &place).await.map(|_| {
                                    job.cursor = Some(cursor);
                                    job.processed += 1;
                                    true
                                })
                            }
                            None => Ok(false),
                        },
                        Err(err) => Err(err.into()),
                    }
                }
            };
            match result {
                Ok(more) => {
                    if !more {
                        job.state = MailCacheJobState::Complete;
                    }
                    let _ = store.run(move |store| store.change_cache_job(&original, &job)).await;
                    if !more {
                        return;
                    }
                }
                Err(err) => {
                    self.fail_cache_job(&store, original, job, err).await;
                    return;
                }
            }
        }
    }

    async fn fail_cache_job(&self, store: &SharedStore, original: MailCacheJob, mut job: MailCacheJob, err: MailError) {
        job.state = MailCacheJobState::Failed;
        job.error = Some(err.message());
        let _ = store.run(move |store| store.change_cache_job(&original, &job)).await;
    }

    /// Last sync and problem for a previously scoped mail account; never exposes credentials.
    pub async fn account_sync_status(&self, account: &str) -> (Option<DateTime<Utc>>, Option<String>) {
        match self.mailbox_of(account).await {
            Ok(mailbox) => {
                let status = mailbox.status();
                (status.last_sync, status.problem)
            }
            Err(_) => (None, None),
        }
    }

    /// The sync state for a new mailbox of the account `id`: its own, taking over what the
    /// account's mailbox before it kept ([`SyncProgress::after`]), so a run the old mailbox still
    /// finishes never writes into it.
    fn progress_of(&self, id: &str) -> Arc<SyncProgress> {
        let mut progress = self.progress.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = match progress.get(id) {
            Some(before) => SyncProgress::after(before),
            None => SyncProgress::new(Arc::clone(&self.progress_wake)),
        };
        let fresh = Arc::new(fresh);
        progress.insert(id.to_string(), Arc::clone(&fresh));
        fresh
    }

    /// The mail accounts whose mail is on and that `reach` sees, or `account` alone of them, in the
    /// order of `accounts.json` (`mail.sync_status`, issue #422). [`MailError::NotFound`] for an
    /// `account` that is not among them.
    pub async fn sync_accounts(&self, reach: Reach<'_>, account: Option<&str>) -> Result<Vec<String>, MailError> {
        let ids: Vec<String> = self
            .entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .map(|entry| entry.mailbox.id().to_string())
            .filter(|id| account.is_none_or(|account| account == id))
            .collect();
        match (account, ids.is_empty()) {
            (Some(_), true) => Err(MailError::NotFound),
            _ => Ok(ids),
        }
    }

    /// The sum of the sync versions of the accounts [`MailService::sync_accounts`] names, and
    /// their sync states in the same order (`stored` still 0). The sum is read before the states,
    /// so a change in between makes the next waiting call answer at once rather than miss it.
    pub async fn sync_states(&self, reach: Reach<'_>, account: Option<&str>) -> (u64, Vec<MailSyncStatus>) {
        let entries = self.entries.read().await;
        let mailboxes: Vec<&Mailbox> = entries
            .iter()
            .map(|entry| &*entry.mailbox)
            .filter(|mailbox| mailbox.settings.services.mail && mailbox.within(reach))
            .filter(|mailbox| account.is_none_or(|account| account == mailbox.id()))
            .collect();
        let version = mailboxes.iter().map(|mailbox| mailbox.progress.version()).fold(0, u64::wrapping_add);
        let states = mailboxes.iter().map(|mailbox| mailbox.progress.status(mailbox.id())).collect();
        (version, states)
    }

    /// The sum of [`MailService::sync_states`] alone.
    async fn sync_version(&self, reach: Reach<'_>, account: Option<&str>) -> u64 {
        self.entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .filter(|entry| account.is_none_or(|account| account == entry.mailbox.id()))
            .map(|entry| entry.mailbox.progress.version())
            .fold(0, u64::wrapping_add)
    }

    /// Waits until the sync version of what `reach` sees (or of `account`) is no longer `after`,
    /// at most [`Timing::sync_wait`] after `arrived`, and in any case until [`Timing::sync_pace`]
    /// after it: a client asking again with each answer, while a run changes the state many times a
    /// second, gets no more than two answers a second. Changes of accounts out of reach wake it,
    /// but it goes on waiting: they never change the sum it watches.
    pub async fn wait_for_sync(&self, reach: Reach<'_>, account: Option<&str>, after: u64, arrived: Instant) {
        let deadline = arrived + self.timing.sync_wait;
        loop {
            // Registered before the version is read, so a change in between still wakes it.
            let notified = self.progress_wake.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.sync_version(reach, account).await != after {
                break;
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return;
            }
        }
        tokio::time::sleep_until((arrived + self.timing.sync_pace).min(deadline)).await;
    }

    /// The stores of the mail accounts `reach` sees, in the order of `accounts.json`, each with
    /// its account id (task M3.1): for a client only the accounts its rights reach
    /// (`Rights::reaches_mail_account`), so an id is looked up in these and nowhere else. Accounts
    /// whose mail is off, or whose store could not be opened, hold no mail and are left out.
    pub async fn stores(&self, reach: Reach<'_>) -> Vec<(String, SharedStore)> {
        self.entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .filter_map(|entry| Some((entry.mailbox.id().to_string(), entry.mailbox.store().ok()?)))
            .collect()
    }

    /// How far the search index of each mail account `reach` sees is (`mail.index_status`, issue
    /// #136), in the order of `accounts.json`; accounts without a store (mail off, not opened)
    /// are left out.
    pub async fn index_progress(&self, reach: Reach<'_>) -> Result<Vec<MailIndexProgress>, MailError> {
        let mailboxes: Vec<Arc<Mailbox>> = self
            .entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .map(|entry| Arc::clone(&entry.mailbox))
            .collect();
        let mut progress = Vec::with_capacity(mailboxes.len());
        for mailbox in mailboxes {
            progress.extend(mailbox.index_progress().await?);
        }
        Ok(progress)
    }

    /// How much mail each category holds and how much of it is unread, over every account in
    /// `reach` (task E12.4): the counts behind `inbox.list_categories`, as `(unread, all)`. With
    /// `only` just that account. The inbox folder only ([`MailStore::unread_by_category`]), and
    /// without the mail on a pile (`piles`), as the category's list leaves it out.
    pub async fn unread_by_category(
        &self,
        reach: Reach<'_>,
        only: Option<&str>,
        piles: &crate::inbox::MailPiles,
    ) -> Result<std::collections::BTreeMap<torro_mail::Category, (u32, u32)>, MailError> {
        let mut counts: std::collections::BTreeMap<torro_mail::Category, (u32, u32)> = Default::default();
        for mailbox in self.reachable(reach, only).await {
            let Ok(store) = mailbox.store() else { continue };
            let piled = piles.all_of(mailbox.id());
            for (category, unread, all) in store.run(move |store| store.unread_by_category(&piled)).await? {
                let held = counts.entry(category).or_insert((0, 0));
                held.0 += unread;
                held.1 += all;
            }
        }
        Ok(counts)
    }

    /// How much mail of `category` every account holds, in any folder (task E15.2): what removing
    /// the category moves. Every account, whatever a client may read – the person removes it for
    /// all of them. A store that cannot be opened is an error, never a 0.
    pub async fn count_category(&self, category: torro_mail::Category) -> Result<u64, MailError> {
        let mut count = 0;
        for mailbox in self.every_mailbox().await {
            count += mailbox.store()?.run(move |store| store.count_category(category)).await?;
        }
        Ok(count)
    }

    /// Files the mail of `category` as `replacement` in every account (task E15.2), keeping where
    /// each category came from. A store that cannot be opened stops it with an error, so the
    /// removal stays noted and is taken up again.
    pub async fn replace_category(
        &self,
        category: torro_mail::Category,
        replacement: torro_mail::Category,
    ) -> Result<usize, MailError> {
        let mut changed = 0;
        for mailbox in self.every_mailbox().await {
            changed += mailbox.store()?.run(move |store| store.replace_category(category, replacement)).await?;
        }
        Ok(changed)
    }

    /// Every mailbox the service holds, its mail on or off: a category is removed from all of
    /// them.
    async fn every_mailbox(&self) -> Vec<Arc<Mailbox>> {
        self.entries.read().await.iter().map(|entry| Arc::clone(&entry.mailbox)).collect()
    }

    /// How far the backlog of each account in `reach` has been sorted (task E12.4): the window the
    /// run uses is the inbox of the last `days` days, at most `limit` messages.
    pub async fn category_progress(
        &self,
        reach: Reach<'_>,
        since: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<(String, u64, u64)>, MailError> {
        let mut progress = Vec::new();
        for mailbox in self.reachable(reach, None).await {
            let Ok(store) = mailbox.store() else { continue };
            let (messages, done) = store.run(move |store| store.category_counts(since, limit)).await?;
            progress.push((mailbox.id().to_string(), messages, done));
        }
        Ok(progress)
    }

    /// Count the selected locally known mail in each reachable account and capture a high-water
    /// sequence for each. The caller checks that explicitly named accounts are in reach.
    pub async fn category_job_preview(
        &self,
        reach: Reach<'_>,
        scope: &torro_ipc::inbox::CategoryJobScope,
    ) -> Result<Vec<(String, torro_ipc::inbox::CategoryJobPreview, i64)>, MailError> {
        let mut result = Vec::new();
        for mailbox in self.reachable(reach, None).await {
            if !scope.accounts.is_empty() && !scope.accounts.iter().any(|id| id == mailbox.id()) {
                continue;
            }
            let store = mailbox.store()?;
            let selected = scope.clone();
            let (preview, maximum) = store.read(move |store| store.category_job_preview(&selected)).await?;
            result.push((mailbox.id().to_string(), preview, maximum));
        }
        Ok(result)
    }

    /// Up to `limit` eligible mail IDs of one account, after its durable cursor.
    pub async fn category_job_batch(
        &self,
        account: &str,
        scope: &torro_ipc::inbox::CategoryJobScope,
        cursor: i64,
        maximum: i64,
        limit: u32,
    ) -> Result<Vec<(i64, String)>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let selected = scope.clone();
        Ok(store.run(move |store| store.category_job_batch(&selected, cursor, maximum, limit)).await?)
    }

    /// Counts every category assignment in accounts this caller may read.
    pub async fn category_clear_preview(&self, reach: Reach<'_>) -> Result<Vec<(String, u64, i64)>, MailError> {
        let mut accounts = Vec::new();
        for mailbox in self.reachable(reach, None).await {
            let (count, maximum) = mailbox.store()?.read(|store| store.category_clear_preview()).await?;
            accounts.push((mailbox.id().to_string(), count, maximum));
        }
        Ok(accounts)
    }

    /// Recount only the accounts frozen into a reset job, without adding newly connected ones.
    pub async fn category_clear_remaining(&self, accounts: &[String]) -> Result<Vec<(String, u64, i64)>, MailError> {
        let mut result = Vec::new();
        for account in accounts {
            let mailbox = self.mailbox_of(account).await?;
            let (count, maximum) = mailbox.store()?.run(|store| store.category_clear_preview()).await?;
            result.push((account.clone(), count, maximum));
        }
        Ok(result)
    }

    /// Clear one bounded account batch, idempotently, leaving every mail and folder in place.
    pub async fn clear_category_batch(
        &self,
        account: &str,
        cursor: i64,
        maximum: i64,
    ) -> Result<(i64, u64), MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        Ok(store.run(move |store| store.clear_category_batch(cursor, maximum, 500)).await?)
    }

    pub async fn clear_model_answers_batch(&self, account: &str) -> Result<u64, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        Ok(store.run(|store| store.clear_model_answers_batch(500)).await?)
    }

    /// Write an automatic answer only while the mail still has the category the job read.
    /// This legacy/job path is intentionally event-free; arrivals use the additive workflow CAS.
    pub async fn set_category_if_unchanged(
        &self,
        account: &str,
        message: &str,
        expected: Option<torro_mail::MailCategory>,
        category: torro_mail::MailCategory,
    ) -> Result<bool, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let id = message.to_string();
        Ok(store.run(move |store| store.set_category_if_unchanged(&id, expected, category)).await?)
    }

    /// Internal workflow feed: a bounded unacknowledged page, including durable waits/failures.
    /// Callers must check current account rights before reading/accepting events for a carrier.
    pub async fn workflow_events(
        &self,
        account: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<Vec<super::store::WorkflowMailEvent>, MailError> {
        let store = self.store(account).await?;
        let after = after.map(str::to_string);
        Ok(store.read(move |store| store.workflow_events(after.as_deref(), limit)).await?)
    }

    /// Acknowledge only AFTER the runner durably accepted/deduplicated this stable event id.
    /// Returns false for waiting inputs (preparation still owns them), unknown or already acked ids.
    pub async fn acknowledge_workflow_event(&self, account: &str, event: &str) -> Result<bool, MailError> {
        let store = self.store(account).await?;
        let event = event.to_string();
        Ok(store.run(move |store| store.acknowledge_workflow_event(&event)).await?)
    }

    /// Event-bearing single classification; bulk/recategorization/automation origins suppress
    /// events. Existing setters and their bool/Result contracts are unchanged.
    pub async fn set_workflow_category(
        &self,
        account: &str,
        message: &str,
        category: Option<torro_mail::MailCategory>,
        origin: super::store::WorkflowCategoryOrigin,
        now: DateTime<Utc>,
    ) -> Result<bool, MailError> {
        let automatic = origin == super::store::WorkflowCategoryOrigin::Arrival;
        if automatic && !self.workflow_preparation_allowed(account).await {
            return Ok(false);
        }
        let store = self.store(account).await?;
        let message = message.to_string();
        let on = self.workflow_preparation_gate();
        Ok(store
            .run(move |store| {
                if automatic && !on() {
                    return Ok(false);
                }
                store.set_workflow_category(&message, category, origin, now)
            })
            .await?)
    }

    pub async fn set_workflow_category_if_unchanged(
        &self,
        account: &str,
        message: &str,
        expected: Option<torro_mail::MailCategory>,
        category: torro_mail::MailCategory,
        origin: super::store::WorkflowCategoryOrigin,
        now: DateTime<Utc>,
    ) -> Result<bool, MailError> {
        let automatic = origin == super::store::WorkflowCategoryOrigin::Arrival;
        if automatic && !self.workflow_preparation_allowed(account).await {
            return Ok(false);
        }
        let store = self.store(account).await?;
        let message = message.to_string();
        let on = self.workflow_preparation_gate();
        Ok(store
            .run(move |store| {
                if automatic && !on() {
                    return Ok(false);
                }
                store.set_workflow_category_if_unchanged(&message, expected, category, origin, now)
            })
            .await?)
    }

    /// Read a workflow input with BODY.PEEK and verify its sender independently of logo settings.
    pub async fn prepare_workflow_body(&self, account: &str, message: &str) -> Result<bool, MailError> {
        if !self.workflow_preparation_allowed(account).await {
            return Ok(false);
        }
        let mailbox = self.mailbox_of(account).await?;
        if !self.workflow_preparation_allowed(account).await {
            return Ok(false);
        }
        Ok(self
            .while_workflow_on(
                account,
                sync::prepare_workflow_body_gated(&mailbox, message, self.workflow_preparation_gate()),
            )
            .await
            .transpose()?
            .unwrap_or(false))
    }

    /// Security input for automatic execution, independent of `SenderLogos`/summary decoration.
    /// `None` must require manual review, not be treated as a verified sender.
    pub async fn workflow_sender_domain(&self, account: &str, message: &str) -> Result<Option<String>, MailError> {
        let store = self.store(account).await?;
        let message = message.to_string();
        Ok(store.read(move |store| store.workflow_sender_domain(&message)).await?)
    }

    /// Bind an automatic job to DKIM verification of its exact raw bytes, not an older cached verdict.
    pub(crate) async fn workflow_verified_sender(&self, raw: &[u8]) -> Option<String> {
        match self.check.verified_domain(raw).await {
            super::check::Checked::Domain(domain) => Some(domain),
            _ => None,
        }
    }

    /// Test support for explicit source retries. Product retries are deliberate `RunWorkflow` jobs.
    #[cfg(test)]
    pub async fn retry_workflow_preparation(&self, account: &str, message: &str) -> Result<bool, MailError> {
        let store = self.store(account).await?;
        let message = message.to_string();
        Ok(store.run(move |store| store.retry_workflow_preparation(&message)).await?)
    }

    /// Keeps `category` with every message of `messages` in the account `account` (task E12.4);
    /// `None` takes it away. Messages the store does not know are skipped.
    pub async fn set_category(
        &self,
        account: &str,
        messages: &[String],
        category: Option<torro_mail::MailCategory>,
    ) -> Result<(), MailError> {
        if messages.is_empty() {
            return Ok(());
        }
        let mailbox = self.mailbox_of(account).await?;
        let store = mailbox.store()?;
        let messages = messages.to_vec();
        store
            .run(move |store| {
                for message in &messages {
                    store.set_category(message, category)?;
                }
                Ok(())
            })
            .await?;
        Ok(())
    }

    /// Marks the messages `messages` of `account` caught as fraud or spam, or no longer (issue
    /// #506). Messages the store does not know are skipped.
    pub async fn set_caught(&self, account: &str, messages: &[String], caught: bool) -> Result<(), MailError> {
        if messages.is_empty() {
            return Ok(());
        }
        let store = self.mailbox_of(account).await?.store()?;
        let messages = messages.to_vec();
        store
            .run(move |store| {
                for message in &messages {
                    store.set_caught(message, caught)?;
                }
                Ok(())
            })
            .await?;
        Ok(())
    }

    /// Keeps the two answers that come with a category (task E12.6).
    pub async fn set_model_answers(
        &self,
        account: &str,
        message: &str,
        needs_reply: Option<bool>,
        urgency: Option<u8>,
    ) -> Result<(), MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let message = message.to_string();
        store.run(move |store| store.set_model_answers(&message, needs_reply, urgency).map(|_| ())).await?;
        Ok(())
    }

    /// Keeps that the decision model found `kinds` of action in the mail `message` (issue #603,
    /// [`super::store::MailStore::detect_suggestions`]); answers the kinds that are new.
    #[allow(dead_code, reason = "compatible unconditional entry point; arrival detection now rechecks live switches")]
    pub async fn detect_suggestions(
        &self,
        account: &str,
        message: &str,
        kinds: Vec<String>,
    ) -> Result<Vec<String>, MailError> {
        self.detect_suggestions_checked(account, message, kinds, Arc::new(|_| true)).await
    }

    /// Recheck live switches inside the writing store task, after every queued store wait.
    pub(crate) async fn detect_suggestions_checked(
        &self,
        account: &str,
        message: &str,
        kinds: Vec<String>,
        allowed: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<Vec<String>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let message = message.to_string();
        Ok(store
            .run(move |store| {
                let kinds = kinds.into_iter().filter(|kind| allowed(kind)).collect::<Vec<_>>();
                store.detect_suggestions(&message, &kinds, Utc::now())
            })
            .await?)
    }

    /// The open suggestions of the mail `message` (issue #603).
    pub async fn suggestions(
        &self,
        account: &str,
        message: &str,
    ) -> Result<Vec<torro_ipc::actions::Suggestion>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let message = message.to_string();
        Ok(store.run(move |store| store.suggestions(&message)).await?)
    }

    /// Keeps what was read out for a suggestion of the mail `message` while its row still has the
    /// state `before` (issue #603, [`super::store::MailStore::keep_suggestion`]); `false` when nothing
    /// was written.
    pub async fn keep_suggestion(
        &self,
        account: &str,
        message: &str,
        suggestion: torro_ipc::actions::Suggestion,
        before: Option<String>,
    ) -> Result<bool, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let message = message.to_string();
        Ok(store.run(move |store| store.keep_suggestion(&message, &suggestion, before.as_deref(), Utc::now())).await?)
    }

    /// The state of the suggestion `kind` of the mail `message`, also a closed one (issue #603).
    pub async fn suggestion_state(
        &self,
        account: &str,
        message: &str,
        kind: &str,
    ) -> Result<Option<String>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let (message, kind) = (message.to_string(), kind.to_string());
        Ok(store.run(move |store| store.suggestion_state(&message, &kind)).await?)
    }

    /// Accepts or dismisses the open suggestion `kind` of the mail `message` (issue #603); `false`
    /// when there is none.
    pub async fn close_suggestion(
        &self,
        account: &str,
        message: &str,
        kind: &str,
        accepted: bool,
    ) -> Result<bool, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let (message, kind) = (message.to_string(), kind.to_string());
        Ok(store.run(move |store| store.close_suggestion(&message, &kind, accepted, Utc::now())).await?)
    }

    /// What a decision model reads of the mail `message` (task E12.6): its headers and the start
    /// of its text, as far as the store holds them. `None` when the store has no such message.
    /// The text is not fetched from the server for this – a mail whose text is not kept yet is
    /// decided on its headers, and a later run sees more.
    pub async fn content_for_category(
        &self,
        account: &str,
        message: &str,
    ) -> Result<Option<crate::categorize::Content>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let wanted = message.to_string();
        let held = store.run(move |store| store.message(&wanted)).await?;
        let Some(message) = held else { return Ok(None) };
        let summary = &message.summary;
        let bulk = message.traits.list_id.is_some()
            || message.traits.precedence.is_some()
            || message.traits.auto_submitted.as_deref().is_some_and(|value| value != "no");
        Ok(Some(crate::categorize::Content {
            subject: summary.subject.clone(),
            from: summary.from.as_ref().map(|from| match &from.name {
                Some(name) => format!("{name} <{}>", from.address),
                None => from.address.clone(),
            }),
            list: message.traits.list_id.clone(),
            bulk,
            date: Some(summary.date),
            // The snippet when the text was never fetched: better than nothing, and a later run
            // sees the whole text once the indexer has it.
            text: message.text.clone().unwrap_or_else(|| summary.snippet.clone()),
        }))
    }

    /// What sorting one mail of `account` again needs (task E15.4): what a model reads, and what
    /// the sorting rules and the headers look at, with the category it has now. `None` when the
    /// store has no such message.
    pub async fn sorting_facts(&self, account: &str, message: &str) -> Result<Option<SortingFacts>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        let wanted = message.to_string();
        let held = store
            .run(move |store| {
                let Some(held) = store.message(&wanted)? else { return Ok(None) };
                let junk = store.folder_by_role(Role::Junk)?.is_some_and(|folder| folder.id == held.summary.folder);
                let size_bytes = store.message_size(&wanted)?;
                Ok(Some((held, junk, size_bytes)))
            })
            .await?;
        let Some((held, junk, size_bytes)) = held else { return Ok(None) };
        let Some(content) = self.content_for_category(account, message).await? else { return Ok(None) };
        Ok(Some(SortingFacts {
            sender: held.summary.from.as_ref().map(|from| from.address.trim().to_lowercase()),
            invite: held.summary.invite.is_some(),
            auto_submitted: held.traits.auto_submitted.clone(),
            bulk: super::inbox_feed::bulk_reason(&held.traits).is_some(),
            junk,
            category: held.summary.category,
            content,
            sort_facts: torro_inbox::rules::SortFacts {
                reply_to: held.reply_to.iter().map(|address| address.address.clone()).collect(),
                recipients: held.summary.to.iter().chain(&held.cc).map(|address| address.address.clone()).collect(),
                has_attachments: Some(held.summary.has_attachments),
                attachment_names: if held.summary.has_attachments && held.attachments.is_empty() {
                    None
                } else {
                    Some(
                        held.attachments
                            .iter()
                            .filter(|part| !part.inline)
                            .flat_map(|part| {
                                part.filename.iter().cloned().chain(std::iter::once(part.content_type.clone()))
                            })
                            .collect(),
                    )
                },
                size_bytes,
                text_complete: held.text.is_some(),
            },
        }))
    }

    /// The mail of `account` in the window the backlog run uses, category or not, newest first
    /// (task E15.4): what sorting again goes through.
    pub async fn in_window(&self, account: &str, since: DateTime<Utc>, limit: u32) -> Result<Vec<String>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        Ok(store.run(move |store| store.in_window(since, limit)).await?)
    }

    /// The mail of `account` that has no category yet, newest first, within the window the
    /// backlog run uses (task E12.6).
    pub async fn uncategorised(
        &self,
        account: &str,
        since: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<String>, MailError> {
        let store = self.mailbox_of(account).await?.store()?;
        Ok(store.run(move |store| store.uncategorised(since, limit)).await?)
    }

    /// The ids of the mail accounts in `reach` that sync mail (task E12.6).
    pub async fn accounts_in(&self, reach: Reach<'_>) -> Vec<String> {
        self.reachable(reach, None).await.iter().map(|mailbox| mailbox.id().to_string()).collect()
    }

    /// The mailboxes in `reach` that sync mail, or just `only` when it is given and in reach.
    ///
    /// **Read access to `mail` is checked here**, not only the account list: what this answers
    /// goes to commands of the area `inbox` (`inbox.list_categories`,
    /// `inbox.get_categorization`, `inbox.catch_up_categories`, task E12.4), so the dispatcher
    /// has weighed `inbox`, never `mail`. A key with the inbox but without mail must see no
    /// number about any mailbox – it gets an empty list, and so zeros everywhere.
    async fn reachable(&self, reach: Reach<'_>, only: Option<&str>) -> Vec<Arc<Mailbox>> {
        if !reads_mail(reach) {
            return Vec::new();
        }
        self.entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .filter(|entry| only.is_none_or(|wanted| entry.mailbox.id() == wanted))
            .map(|entry| Arc::clone(&entry.mailbox))
            .collect()
    }

    /// One step of the indexer of `account` by hand ([`sync::backfill`] of up to `limit` texts),
    /// for tests, whose services run no indexer task.
    #[cfg(test)]
    pub(crate) async fn backfill_now(&self, account: &str, limit: u32) -> Result<usize, MailError> {
        let mailbox = self.mailbox_of(account).await?;
        sync::backfill(&mailbox, limit, Utc::now()).await
    }

    /// The ids (`mail:<address>`) of the mail accounts whose mail is on and that `reach` sees, in
    /// the order of `accounts.json` (task M3.2): where the opaque ids of a request (`m:…`, `f:…`)
    /// are looked up, one store after the other. A client never learns of the others.
    pub async fn accounts_within(&self, reach: Reach<'_>) -> Vec<String> {
        self.entries
            .read()
            .await
            .iter()
            .filter(|entry| entry.mailbox.settings.services.mail && entry.mailbox.within(reach))
            .map(|entry| entry.mailbox.id().to_string())
            .collect()
    }

    /// The servers, address and sender name of `account` (task M3.2: the sender of a draft). It
    /// holds no password. [`MailError::NotFound`] for an unknown account or one whose mail is off.
    pub async fn config(&self, account: &str) -> Result<MailAccountConfig, MailError> {
        Ok(self.mailbox_of(account).await?.config.clone())
    }

    /// The save targets of attachments (task M12.3, [`super::save::SaveTargets`]), the same for every
    /// account.
    pub fn save_targets(&self) -> &super::save::SaveTargets {
        &self.save_targets
    }

    /// The mail filters (issue #339, [`super::filters::MailFilters`]), in the order the person keeps
    /// them; each for one account or every one.
    pub fn filters(&self) -> &super::filters::MailFilters {
        &self.filters
    }

    /// What `{account}` of a save target's scheme names for `account` (task M12.3): the account's
    /// display name, else its address. `None` for an unknown account or one whose mail is off.
    pub async fn account_name(&self, account: &str) -> Option<String> {
        let mailbox = self.mailbox_of(account).await.ok()?;
        let named = mailbox.account.display_name.as_deref().map(str::trim).filter(|name| !name.is_empty());
        Some(named.map_or_else(|| mailbox.config.address.clone(), str::to_string))
    }

    /// The managed folder for attachments ([`AttachmentCache`]): where `mail.get_attachment` puts
    /// files (task M3.1) and the only place a client key may attach files from (security rule 1
    /// of task M2.1). `None` without a home directory; then a client key attaches no file at all.
    pub fn attachment_cache(&self) -> Option<AttachmentCache> {
        self.dirs.as_ref().map(AttachmentCache::new)
    }

    /// Notes `list` at the account `id` as its folder sync would ([`Mailbox::note_folders`]), for
    /// tests whose fake server leaves no role open.
    #[cfg(test)]
    pub(crate) async fn note_folders_of(&self, id: &str, list: &FolderList) {
        if let Some(entry) = self.entries.read().await.iter().find(|entry| entry.mailbox.id() == id) {
            entry.mailbox.note_folders(list);
        }
    }

    /// The account's settings (task M3.3: the signature put under a sent message).
    /// [`MailError::NotFound`] for an unknown account or one whose mail is off.
    pub(crate) async fn settings(&self, account: &str) -> Result<MailSettings, MailError> {
        Ok(self.mailbox_of(account).await?.settings.clone())
    }

    /// Who hands the mail of `account` to its SMTP server (task M3.3): its SMTP server, login and
    /// password, after the host was resolved like every IMAP host ([`Connector::addresses`]); it
    /// connects to those addresses and nowhere else (task M2.7b) and trusts the certificates the
    /// account keeps besides the system's (issue #284; any other is `SmtpError::Untrusted` before
    /// the login). Nothing is sent yet. [`MailError::Auth`] when the password was refused before
    /// (the same password signs in to SMTP), [`MailError::NoPassword`], [`MailError::NotPublic`]
    /// and [`MailError::Offline`] as for connecting.
    pub(crate) async fn smtp(&self, account: &str) -> Result<SmtpSubmitter, MailError> {
        let mailbox = self.mailbox_of(account).await?;
        // After a sign-in try that runs ([`Mailbox::trying`], issue #1030): a password a "Retry" read
        // and the server refused is not sent to SMTP as well.
        let _trying = mailbox.trying.lock().await;
        if mailbox.refused() {
            return Err(MailError::Auth);
        }
        let password = mailbox.password()?;
        let server = &mailbox.config.smtp;
        let addresses = self.connector.addresses(&server.host, server.port).await?;
        Ok(SmtpSubmitter::new(server.clone(), mailbox.account.login_name.clone(), password)
            .trusting(fingerprints(&mailbox.config.trusted_certificates))
            .pinned_to(addresses))
    }

    /// The SMTP server of `account` refused its password (task M3.3): the account shows "Password
    /// was refused" as for a refused IMAP sign-in, and nothing signs in with that password again
    /// (IMAP or SMTP, [`MailService::smtp`]) until the account is connected anew, so no server
    /// locks the account for repeated tries. An unknown account is nothing to note.
    pub(crate) async fn note_password_refused(&self, account: &str) {
        if let Ok(mailbox) = self.mailbox_of(account).await {
            mailbox.note_failure(&MailError::Auth);
        }
    }

    /// The send journal and the Sent copies waiting to be filed (task M3.3, [`Outbox`]), opened
    /// under `<data>/mail/` on first use and shared by every send, so two sends of the same draft
    /// never run at once. [`MailError::Store`] without a home directory or when it cannot be made.
    pub(crate) async fn outbox(&self) -> Result<Arc<Outbox>, MailError> {
        let dirs = self.dirs.clone().ok_or_else(|| {
            MailError::Store(MailStoreError::Io(io::Error::other("no home directory to keep sent mail in")))
        })?;
        let opened = self
            .outbox
            .get_or_try_init(|| async move {
                match tokio::task::spawn_blocking(move || Outbox::open(&dirs)).await {
                    Ok(opened) => opened.map(Arc::new),
                    Err(err) => Err(MailStoreError::Io(io::Error::other(err.to_string()))),
                }
            })
            .await?;
        Ok(Arc::clone(opened))
    }

    async fn mailbox_of(&self, account: &str) -> Result<Arc<Mailbox>, MailError> {
        self.entries
            .read()
            .await
            .iter()
            .find(|entry| entry.mailbox.id() == account && entry.mailbox.settings.services.mail)
            .map(|entry| Arc::clone(&entry.mailbox))
            .ok_or(MailError::NotFound)
    }
}

/// A sign-in [`MailService::check_sign_in`] found good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    /// The roles the server leaves open (two candidate folders with mail).
    pub open_roles: Vec<Role>,
    /// The trusted certificates of the sign-in that IMAP or SMTP showed, each once, IMAP's first;
    /// empty when the system trusted both servers. Only these (and CalDAV's) are worth keeping.
    pub pinned: Vec<Fingerprint>,
}

/// The health of a mail account with two parts, mail and calendars (task M2.7): a problem of
/// either is the account's (the mail part's first), else unsure while either is, else fine.
fn joined(mail: Health, calendars: Health) -> Health {
    match (mail, calendars) {
        (problem @ Health::Problem { .. }, _) | (_, problem @ Health::Problem { .. }) => problem,
        (Health::Unsure, _) | (_, Health::Unsure) => Health::Unsure,
        (Health::Fine, Health::Fine) => Health::Fine,
    }
}

/// `after` signs in where `before` did: the same id, kind, login, servers (IMAP, SMTP, CalDAV) and
/// trusted certificates (issue #284). Only [`MailService::save_account`] may change these, after
/// the servers took the password.
fn same_sign_in(before: &Account, after: &Account) -> bool {
    let servers = |account: &Account| {
        account.mail.as_ref().map(|mail| {
            (
                mail.address.clone(),
                mail.imap.clone(),
                mail.smtp.clone(),
                mail.caldav.clone(),
                mail.trusted_certificates.clone(),
            )
        })
    };
    before.id == after.id
        && before.kind == after.kind
        && before.server == after.server
        && before.login_name == after.login_name
        && servers(before) == servers(after)
}

/// What sorting a mail again looks at (task E15.4, [`MailService::sorting_facts`]): all of it from
/// outside but `category`.
#[derive(Debug, Clone)]
pub struct SortingFacts {
    /// The sender's address in small letters; `None` without one.
    pub sender: Option<String>,
    /// The mail invites to an event.
    pub invite: bool,
    /// What `Auto-Submitted` says, if anything.
    pub auto_submitted: Option<String>,
    /// Sent automatically or to a list ([`super::inbox_feed::bulk_reason`]): never Personal for
    /// being from a contact (issue #390).
    pub bulk: bool,
    /// It lies in the folder the server keeps junk in: never Personal for being from a contact
    /// either.
    pub junk: bool,
    /// The category it has now.
    pub category: Option<torro_mail::MailCategory>,
    /// What a model reads of it.
    pub content: crate::categorize::Content,
    pub sort_facts: torro_inbox::rules::SortFacts,
}

#[cfg(test)]
pub(crate) mod tests {
    #[tokio::test]
    async fn upload_payloads_are_admitted_before_waiting_for_account_reload() {
        use crate::mail::{images, store::DraftAuthor, write};
        use futures_util::FutureExt as _;
        use torro_ipc::Request;
        let mail = super::MailService::without_home();
        // Reload holds this actual lock while opening account stores. No timing or network
        // assumptions: poll the real app/client paths while that account phase stays blocked.
        let _reload = mail.entries.write().await;
        for _ in 0..8 {
            let request = Request::UploadMailImage {
                account: "mail:a".into(),
                upload: None,
                offset: 0,
                base64: "A".repeat(torro_ipc::mail::IMAGE_CHUNK_BYTES).into(),
                finish: false,
            };
            let Request::UploadMailImage { base64, .. } = &request else { panic!("upload") };
            let app = images::handle(&mail, crate::pim::Reach::Suite, &DraftAuthor::App, request.clone(), None);
            assert!(app.now_or_never().is_none(), "account lookup remains blocked");
            assert!(base64.is_reserved(), "app payload must already be charged before waiting for reload");
            let request = Request::UploadMailImage {
                account: "mail:a".into(),
                upload: None,
                offset: 0,
                base64: "AAAA".into(),
                finish: false,
            };
            let Request::UploadMailImage { base64, .. } = &request else { panic!("upload") };
            let client = write::client_refusal(&mail, "owner", crate::pim::Reach::Suite, &request, None);
            assert!(client.now_or_never().is_none(), "client account lookup remains blocked");
            assert!(base64.is_reserved(), "client payload must be charged before locate/account awaits");
        }
    }
    use std::path::Path;

    use torro_mail::{Endpoint, Flag, Security, Services};

    use super::*;
    use crate::account::github::tests::{MemoryTokens, accounts_file};
    use crate::mail::sync::fake::{self, FakeImap};

    pub(crate) const PASSWORD: &str = "hunter2-imap";

    /// Fast enough for tests: no sync of all folders on its own (only IDLE), retries after 50 ms.
    const TEST_TIMING: Timing = Timing {
        poll: Duration::from_secs(3600),
        idle_max: Duration::from_secs(3600),
        retry_first: Duration::from_millis(50),
        retry_max: Duration::from_millis(200),
        index: false,
        // Long enough that "answered before the wait was over" stays clear on a busy machine.
        sync_wait: Duration::from_millis(2000),
        sync_pace: Duration::from_millis(100),
    };

    /// The fake server's connections: its test CA, every address allowed as in the core. SMTP
    /// takes `smtp_password` for any login at any server, without a connection; what it was asked
    /// is kept in `smtp_asked`.
    fn test_connector(smtp_password: &str, smtp_asked: Arc<StdMutex<Vec<String>>>) -> Connector {
        let accepted = Secret::new(smtp_password);
        let check = move |server: &Endpoint, login: &str, password: &Secret| {
            smtp_asked.lock().expect("record").push(format!("{}:{} {login}", server.host, server.port));
            if *password == accepted { Ok(()) } else { Err(SmtpError::Auth) }
        };
        Connector {
            trust: fake::trust(),
            allowed: |_| true,
            smtp: SmtpCheck::Fake(Arc::new(check)),
            lookup: Lookup::System,
        }
    }

    /// The service on `dir`: accounts in `dir/config/accounts.json`, stores below `dir`, the
    /// keychain `secrets`, connections to the fake server only; SMTP takes [`PASSWORD`].
    /// A web that is never reachable: the logos of a test's service ask nothing.
    pub(crate) struct NoWeb;

    impl super::LogoWeb for NoWeb {
        fn txt<'a>(&'a self, _name: &'a str) -> super::super::logos::WebFuture<'a, Vec<String>> {
            Box::pin(async { Err(super::super::logos::WebError::Offline) })
        }

        fn get<'a>(
            &'a self,
            _url: &'a reqwest::Url,
            _max: usize,
        ) -> super::super::logos::WebFuture<'a, super::super::logos::Reply> {
            Box::pin(async { Err(super::super::logos::WebError::Offline) })
        }
    }

    pub(crate) fn service_in(dir: &Path, secrets: &MemoryTokens) -> MailService {
        service_with_smtp(dir, secrets, PASSWORD).0
    }

    /// [`service_in`] with an SMTP server that takes `smtp_password`, and the record of what it was
    /// asked (`host:port login`).
    pub(crate) fn service_with_smtp(
        dir: &Path,
        secrets: &MemoryTokens,
        smtp_password: &str,
    ) -> (MailService, Arc<StdMutex<Vec<String>>>) {
        service_trusting(dir, secrets, smtp_password, fake::trust())
    }

    /// [`service_with_smtp`] whose servers are checked against `trust` instead of the fake's test
    /// CA. With `Trust::Only(Vec::new())` the fake IMAP server's certificate is one the system
    /// does not trust, as a self-signed one on a home server (issue #284).
    pub(crate) fn service_trusting(
        dir: &Path,
        secrets: &MemoryTokens,
        smtp_password: &str,
        trust: Trust,
    ) -> (MailService, Arc<StdMutex<Vec<String>>>) {
        let dirs = MailDirs::new(&dir.join("data"), &dir.join("cache"));
        let asked = Arc::new(StdMutex::new(Vec::new()));
        let connector = Connector { trust, ..test_connector(smtp_password, Arc::clone(&asked)) };
        let service =
            MailService::new(Some(accounts_file(dir)), Arc::new(secrets.clone()), Some(dirs), connector, TEST_TIMING);
        (service, asked)
    }

    /// The mail account `address` on `server`, signed in to as `address`.
    pub(crate) fn mail_account(address: &str, server: &Endpoint) -> Account {
        let config = MailAccountConfig {
            address: address.into(),
            sender_name: String::new(),
            imap: server.clone(),
            smtp: Endpoint { host: "smtp.example.org".into(), port: 587, security: Security::StartTls },
            caldav: None,
            trusted_certificates: Vec::new(),
        };
        Account::mail(config, address, "example.org", MailSettings::default()).expect("a valid address")
    }

    /// Stores `accounts` in `dir` and `password` for each of them.
    pub(crate) fn store_accounts(dir: &Path, secrets: &MemoryTokens, accounts: &[(&Account, &str)]) {
        let file = accounts_file(dir);
        std::fs::create_dir_all(file.parent().expect("config dir")).expect("config dir");
        let list: Vec<Account> = accounts.iter().map(|(account, _)| (*account).clone()).collect();
        account::save_to(&file, &list).expect("accounts stored");
        for (account, password) in accounts {
            secrets.put(&account.id, password);
        }
    }

    /// A mailbox for `account` without a worker, for the sync's own tests.
    pub(crate) async fn mailbox_in(dir: &Path, account: Account, password: &str) -> Mailbox {
        let service = service_in(dir, &MemoryTokens::default());
        let config = account.mail.clone().expect("a mail account");
        service.mailbox(account, config, Password::Known(Secret::new(password))).await
    }

    /// Waits up to ten seconds for `check` to hold.
    pub(crate) async fn eventually<F, Fut>(what: &str, mut check: F)
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        let until = Instant::now() + Duration::from_secs(10);
        while !check().await {
            assert!(Instant::now() < until, "timed out waiting for: {what}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn info_of(service: &MailService, id: &str) -> AccountInfo {
        service.infos(Reach::Suite).await.into_iter().find(|info| info.id == id).expect("listed")
    }

    fn state_of(info: &AccountInfo) -> (Option<DateTime<Utc>>, Option<String>) {
        match &info.state {
            AccountState::Connected { last_sync, problem, .. } => (*last_sync, problem.clone()),
            other => panic!("a mail account is connected, got {other:?}"),
        }
    }

    async fn synced(service: &MailService, id: &str) -> bool {
        state_of(&info_of(service, id).await).0.is_some()
    }

    /// #395: a reader that does not open leaves the reads to the writer, and it is not tried again
    /// with every read but after [`READER_RETRY`].
    #[tokio::test]
    async fn a_read_falls_back_to_the_writer() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dirs = MailDirs::new(&tmp.path().join("data"), &tmp.path().join("cache"));
        let mut store = SharedStore::new(MailStore::open(&dirs, "mail:anna@example.org").expect("store"));
        store.run(|store| store.upsert_folder("INBOX", "INBOX", Some(Role::Inbox))).await.expect("a folder");
        store.place =
            Arc::new(("mail:anna@example.org".into(), tmp.path().join("missing").join("store.sqlite"), dirs.clone()));
        for _ in 0..2 {
            let folders = store.read(|store| store.folders()).await.expect("read over the writer");
            assert_eq!(folders.len(), 1);
            assert!(matches!(*store.reader.lock().unwrap_or_else(PoisonError::into_inner), Reader::Failed(_)));
        }
    }

    /// #395: a read goes over its own connection – it neither waits while the writer is held, as a
    /// long step of the sync holds it, nor misses what the writer committed before.
    #[tokio::test]
    async fn a_read_does_not_wait_for_the_writer() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dirs = MailDirs::new(&tmp.path().join("data"), &tmp.path().join("cache"));
        let store = SharedStore::new(MailStore::open(&dirs, "mail:anna@example.org").expect("store"));
        store.run(|store| store.upsert_folder("INBOX", "INBOX", Some(Role::Inbox))).await.expect("a folder");

        let (held, (locked, release)) = (Arc::clone(&store.writer), std::sync::mpsc::channel());
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let blocker = std::thread::spawn(move || {
            let _writer = held.lock().unwrap_or_else(PoisonError::into_inner);
            locked.send(()).expect("told");
            let _ = wait.recv();
        });
        release.recv().expect("the writer is held");
        let read = tokio::time::timeout(Duration::from_secs(3), store.read(|store| store.folders())).await;
        go.send(()).expect("let go");
        blocker.join().expect("the blocker ends");
        let folders = read.expect("the read did not wait for the writer").expect("read");
        assert_eq!(folders.len(), 1, "it sees what the writer committed");
        assert!(
            matches!(*store.reader.lock().unwrap_or_else(PoisonError::into_inner), Reader::Open(_)),
            "over its own connection"
        );
    }

    async fn subjects(service: &MailService, id: &str) -> Vec<String> {
        let store = service.store(id).await.expect("store");
        store
            .run(|store| {
                let query = crate::mail::store::SearchQuery::default();
                Ok(store.search(&query, 500, 0)?.into_iter().map(|summary| summary.subject).collect())
            })
            .await
            .expect("searched")
    }

    #[tokio::test]
    async fn new_mail_arrives_through_idle_and_is_announced() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        server.add("INBOX", &fake::mail("Before", 1, None), &[]);
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        let mut changes = service.subscribe();
        service.reload().await;

        let first = changes.recv().await.expect("the first sync is announced");
        assert!(first.initial && first.new.len() == 1 && first.role == Some(Role::Inbox), "{first:?}");
        eventually("the inbox watched", || async { idling(&server) }).await;
        server.add("INBOX", &fake::mail("Pushed", 0, None), &[]);
        let pushed = changes.recv().await.expect("the new mail is announced");
        assert_eq!((pushed.account.as_str(), pushed.new.len(), pushed.initial), (account.id.as_str(), 1, false));
        assert_eq!(subjects(&service, &account.id).await, ["Pushed", "Before"]);
        let lines = server.lines();
        let idle = lines.iter().position(|line| line.ends_with(" IDLE")).expect("idled");
        assert_eq!(lines[idle + 1], "DONE", "the IDLE ended for the new mail: {lines:?}");
    }

    /// A connection of the fake waits in IDLE (it may have just ended it again).
    fn idling(server: &FakeImap) -> bool {
        server.lines().iter().any(|line| line.ends_with(" IDLE"))
    }

    #[tokio::test]
    async fn a_flag_changed_elsewhere_reaches_the_store_through_idle_and_the_full_sync() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let inbox_uid = server.add("INBOX", &fake::mail("In the inbox", 1, None), &[]);
        let archive_uid = server.add("Archive", &fake::mail("Archived", 2, None), &["\\Seen"]);
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        service.reload().await;
        eventually("the inbox watched", || async { idling(&server) }).await;
        let mut changes = service.subscribe();

        server.set_flags("INBOX", inbox_uid, &["\\Seen", "\\Flagged"]);
        let change = changes.recv().await.expect("announced");
        assert_eq!((change.flags.len(), change.new.len(), change.role), (1, 0, Some(Role::Inbox)));
        let flags_of = |id: String| {
            let service = &service;
            let account = account.id.clone();
            async move {
                let store = service.store(&account).await.expect("store");
                store.run(move |store| Ok(store.summary(&id)?.map(|s| s.flags))).await.expect("read").expect("there")
            }
        };
        assert_eq!(flags_of(change.flags[0].clone()).await, [Flag::Seen, Flag::Flagged]);

        // The archive is not watched: the sync of all folders (every five minutes, or now) sees it.
        server.set_flags("Archive", archive_uid, &[]);
        service.sync_all(Reach::Suite).await.expect("synced");
        let change = changes.recv().await.expect("announced");
        assert_eq!((change.flags.len(), change.role), (1, Some(Role::Archive)));
        assert!(flags_of(change.flags[0].clone()).await.is_empty());
    }

    #[tokio::test]
    async fn a_dropped_connection_is_made_again_and_the_sync_goes_on() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        service.reload().await;
        eventually("the first sync", || synced(&service, &account.id)).await;
        let logins = server.logins();

        server.drop_connections();
        server.add("INBOX", &fake::mail("After the break", 0, None), &[]);
        eventually("the mail after the break", || async {
            subjects(&service, &account.id).await == ["After the break"]
        })
        .await;
        assert!(server.logins() > logins, "signed in again");
        eventually("no problem left", || async { state_of(&info_of(&service, &account.id).await).1.is_none() }).await;
    }

    #[tokio::test]
    async fn two_accounts_stay_apart_and_a_refused_password_is_a_problem_at_its_account_only() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (good, bad) = (FakeImap::start(PASSWORD).await, FakeImap::start("another password").await);
        good.add("INBOX", &fake::mail("For Anna", 0, None), &[]);
        bad.add("INBOX", &fake::mail("For Bernd", 0, None), &[]);
        let secrets = MemoryTokens::default();
        let anna = mail_account("anna@example.org", &good.endpoint);
        let bernd = mail_account("bernd@example.org", &bad.endpoint);
        store_accounts(dir.path(), &secrets, &[(&anna, PASSWORD), (&bernd, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        service.reload().await;

        eventually("Anna's sync", || synced(&service, &anna.id)).await;
        eventually("Bernd's problem", || async { state_of(&info_of(&service, &bernd.id).await).1.is_some() }).await;
        assert_eq!(subjects(&service, &anna.id).await, ["For Anna"]);
        assert!(subjects(&service, &bernd.id).await.is_empty(), "nothing of Anna's in Bernd's store");
        let (last_sync, problem) = state_of(&info_of(&service, &bernd.id).await);
        assert_eq!((last_sync, problem.as_deref()), (None, Some(tr("Password was refused"))));
        let checks = service.account_checks(Utc::now()).await.expect("loaded");
        assert_eq!(checks[0].health, Health::Fine);
        assert!(matches!(checks[1].health, Health::Problem { trouble: Trouble::SignInRefused, .. }), "{checks:?}");

        // Not tried again on its own, nor by a sync: the server would lock the account.
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(bad.logins(), 1);
        let err = service.sync_all(Reach::Suite).await.expect_err("Bernd's account fails the sync");
        assert_eq!(err.code(), "auth");
        assert_eq!(bad.logins(), 1);
        assert!(synced(&service, &anna.id).await, "Anna's account synced anyway");
        let listed = format!("{:?}", service.infos(Reach::Suite).await);
        assert!(!listed.contains(PASSWORD) && !listed.contains("another password"), "{listed}");
        assert!(!bad.lines().iter().any(|line| line.contains(PASSWORD)), "the log of the fake shows no password");
    }

    #[tokio::test]
    async fn an_account_with_mail_switched_off_is_listed_but_never_synced() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let secrets = MemoryTokens::default();
        let mut account = mail_account("anna@example.org", &server.endpoint);
        account.mail_settings = Some(MailSettings {
            services: Services { mail: false, calendars: true, tasks: true },
            ..Default::default()
        });
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        service.reload().await;

        assert_eq!(service.infos(Reach::Suite).await.len(), 1);
        assert!(!service.syncs_any(Reach::Suite).await);
        service.sync_all(Reach::Suite).await.expect("nothing to sync");
        assert_eq!(service.store(&account.id).await.map(drop).map_err(|err| err.code()), Err("not-found"));
        assert_eq!(service.command(&account.id).await.map(drop).map_err(|err| err.code()), Err("not-found"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(server.logins(), 0);
        let checks = service.account_checks(Utc::now()).await.expect("loaded");
        assert_eq!(checks[0].health, Health::Fine);
    }

    /// Task W.2: with mail turned off the account is there but nothing fetches; turned on again,
    /// its worker syncs.
    #[tokio::test]
    async fn mail_turned_off_keeps_the_accounts_and_fetches_nothing_until_it_is_on() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        service.pause_from_start(true);
        service.reload().await;
        assert_eq!(service.infos(Reach::Suite).await.len(), 1, "the account is listed");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(server.logins(), 0, "nothing is fetched");

        service.set_paused(false).await;
        eventually("the first sync", || synced(&service, &account.id)).await;
        service.set_paused(true).await;
        assert_eq!(service.infos(Reach::Suite).await.len(), 1, "still listed");
    }

    #[tokio::test]
    async fn an_account_without_a_password_asks_to_sign_in_again_and_sends_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[]);
        account::save_to(&accounts_file(dir.path()), std::slice::from_ref(&account)).expect("stored");
        let service = service_in(dir.path(), &secrets);
        service.reload().await;

        assert!(service.syncs_any(Reach::Suite).await, "accounts.sync has something to say");
        let err = service.sync_all(Reach::Suite).await.expect_err("no password");
        assert_eq!(
            (err.code(), err.message()),
            ("auth", tr("Sign in again: no password is stored on this device").into())
        );
        let checks = service.account_checks(Utc::now()).await.expect("loaded");
        assert!(matches!(checks[0].health, Health::Problem { trouble: Trouble::PasswordMissing, .. }), "{checks:?}");
        // Issue #1030: the mail part says so, for the mail window's bar.
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("a sign-in problem");
        assert_eq!((problem.kind, problem.last_attempt), (SignInKind::Missing, None));
        assert_eq!(server.logins(), 0);
    }

    #[tokio::test]
    async fn reloading_keeps_what_did_not_change_and_stops_what_was_removed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let secrets = MemoryTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);
        assert!(service.account_checks(Utc::now()).await.is_none(), "not loaded yet");
        service.reload().await;
        eventually("the first sync", || synced(&service, &account.id)).await;
        // The worker signs in a second time for IDLE only after the first sync: count once it idles,
        // or a loaded machine counts before that login and sees it later as one made by the reload.
        eventually("the worker idles", || async { server.lines().iter().any(|line| line.ends_with(" IDLE")) }).await;
        let logins = server.logins();
        service.reload().await;
        assert!(synced(&service, &account.id).await, "the same account keeps its state");
        assert_eq!(server.logins(), logins, "and its connections");

        store_accounts(dir.path(), &secrets, &[]);
        service.reload().await;
        assert!(service.infos(Reach::Suite).await.is_empty());
        assert_eq!(service.store(&account.id).await.map(drop).map_err(|err| err.code()), Err("not-found"));
    }

    #[tokio::test]
    async fn reload_refreshes_old_logos_without_new_mail_only_when_mail_can_run() {
        use crate::mail::logos::{
            Reply,
            tests::{FakeWeb, old_cache, picture},
        };

        let server = FakeImap::start(PASSWORD).await;
        for mode in ["running", "paused", "mail-off", "no-password", "no-account", "logos-off", "no-store"] {
            let dir = tempfile::tempdir().expect("temp dir");
            let cache = dir.path().join("logos");
            let old = old_cache(&cache);
            let web = Arc::new(FakeWeb::default().page(
                "https://github.example/apple-touch-icon.png",
                Reply::Body(picture(180, 180, image::ImageFormat::Png)),
            ));
            let logos = Arc::new(SenderLogos::new(Some(cache.clone()), web.clone()).without_gap());
            let secrets = MemoryTokens::default();
            let mut account = mail_account("anna@example.org", &server.endpoint);
            if mode == "mail-off" {
                account.mail_settings = Some(MailSettings {
                    services: Services { mail: false, ..Services::default() },
                    ..MailSettings::default()
                });
            }
            if mode == "no-password" {
                std::fs::create_dir_all(accounts_file(dir.path()).parent().expect("config dir")).expect("dir");
                account::save_to(&accounts_file(dir.path()), &[account]).expect("account");
            } else if mode == "no-account" {
                store_accounts(dir.path(), &secrets, &[]);
            } else {
                store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
            }
            let mut service =
                service_in(dir.path(), &secrets).with_sender_logos(logos.clone(), Arc::new(SenderCheck::offline()));
            if mode == "no-store" {
                service.dirs = None;
            }
            service.pause_from_start(mode == "paused");
            service.set_logo_switch(Arc::new(move || mode != "logos-off"));
            service.reload().await;
            if mode == "running" {
                eventually("old logo refreshed without new mail", || async {
                    logos.png("github.example").is_some_and(|png| png != old)
                })
                .await;
                service.reload().await;
                assert_eq!(
                    web.asked(),
                    ["https://github.example/", "https://github.example/apple-touch-icon.png"],
                    "no repeated migration"
                );
            } else {
                tokio::time::sleep(Duration::from_millis(50)).await;
                assert!(web.asked().is_empty(), "{mode}: no logo request");
                logos.set_switch(Arc::new(|| true));
                assert_eq!(logos.png("github.example"), Some(old));
            }
        }
    }

    #[tokio::test]
    async fn the_command_connection_is_kept_when_released_and_made_anew_when_dropped() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let account = mail_account("anna@example.org", &server.endpoint);
        let mailbox = mailbox_in(dir.path(), account, PASSWORD).await;

        let mut command = mailbox.command().await.expect("connected");
        command.session().noop().await.expect("noop");
        command.release();
        let mut command = mailbox.command().await.expect("the same connection");
        command.session().noop().await.expect("noop");
        assert_eq!(server.logins(), 1);
        drop(command);
        mailbox.command().await.expect("a new connection").release();
        assert_eq!(server.logins(), 2, "a dropped command leaves no session behind");
    }

    /// Issue #284: the servers of a mail account come from people only, so the core connects to
    /// every one: on this computer, in the local network, or a name that points there. Only a
    /// service without a home directory connects nowhere.
    #[tokio::test]
    async fn the_core_connects_to_every_mail_server_a_person_typed() {
        let connector = Connector::system();
        for host in ["127.0.0.1", "10.0.0.8", "192.168.1.2", "::1", "169.254.1.1"] {
            let found = connector.addresses(host, 993).await.expect("allowed");
            assert_eq!(found.iter().map(|address| address.ip().to_string()).collect::<Vec<_>>(), [host]);
        }
        let home = SocketAddr::from(([192, 168, 1, 2], 993));
        let named =
            Connector { lookup: Lookup::Fake(Arc::new(move |_: &str, _: u16| vec![home])), ..Connector::system() };
        assert_eq!(named.addresses("mail.home.arpa", 993).await.expect("a name on a local address"), [home]);
        let refused = Connector::nowhere().addresses("127.0.0.1", 993).await.expect_err("nowhere");
        assert!(matches!(refused, MailError::NotPublic), "{refused:?}");
    }

    /// Task M2.7b: the name is resolved once per connection, and the session goes to what that
    /// found. The IMAP server is configured as `localhost` on a port where nothing listens; only
    /// the resolved address leads to the fake, whose certificate names `localhost` (TLS checks the
    /// host name, not the address). When the name points elsewhere, the session goes there.
    #[tokio::test]
    async fn the_session_goes_to_the_resolved_address_under_the_host_name() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let lookups = Arc::new(StdMutex::new(Vec::new()));
        let answer = Arc::new(StdMutex::new(SocketAddr::from(([127, 0, 0, 1], server.endpoint.port))));
        let (asked, answering) = (Arc::clone(&lookups), Arc::clone(&answer));
        let mut connector = test_connector(PASSWORD, Arc::default());
        connector.lookup = Lookup::Fake(Arc::new(move |host: &str, port: u16| {
            asked.lock().expect("record").push(format!("{host}:{port}"));
            vec![*answering.lock().expect("answer")]
        }));
        let dirs = MailDirs::new(&dir.path().join("data"), &dir.path().join("cache"));
        let service = MailService::new(
            Some(accounts_file(dir.path())),
            Arc::new(MemoryTokens::default()),
            Some(dirs),
            connector,
            TEST_TIMING,
        );
        let configured = Endpoint { host: "localhost".into(), port: 9, security: Security::Tls };
        let account = mail_account("anna@example.org", &configured);
        let config = account.mail.clone().expect("a mail account");
        let mailbox = service.mailbox(account, config, Password::Known(Secret::new(PASSWORD))).await;

        mailbox.connect().await.expect("signed in at the resolved address").logout().await.expect("bye");
        assert_eq!((server.logins(), lookups.lock().expect("record").clone()), (1, vec!["localhost:9".to_string()]));

        // The name now points to a port where nothing listens: the session goes there, not to the
        // configured port or the address of the first lookup.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
        *answer.lock().expect("answer") = closed.local_addr().expect("address");
        drop(closed);
        assert!(matches!(mailbox.connect().await, Err(MailError::Offline(_))));
        assert_eq!((server.logins(), lookups.lock().expect("record").len()), (1, 2));
    }

    #[test]
    fn errors_carry_api_codes_and_say_what_happened() {
        assert_eq!(MailError::NotFound.code(), "not-found");
        assert_eq!(MailError::Auth.code(), "auth");
        assert_eq!(MailError::Auth.message(), tr("Password was refused"));
        assert_eq!(MailError::from(ImapError::Auth("NO [AUTHENTICATIONFAILED] anna".into())).code(), "auth");
        assert_eq!(MailError::from(ImapError::Offline("gone".into())).code(), "offline");
        assert_eq!(MailError::from(ImapError::NotFound("Old".into())).code(), "not-found");
        let refused = MailError::from(ImapError::Protocol("SELECT \"Geheimprojekt\": NO [ALERT] hi".into()));
        assert!(!refused.message().contains("Geheimprojekt"), "server words stay in the log");
        assert!(refused.to_string().contains("Geheimprojekt"), "the log has them");
        assert_eq!(
            MailError::NotPublic.response(),
            Response::Error { code: "error".into(), message: tr("The mail server cannot be used.").into() }
        );
    }

    /// Issue #284: a certificate nobody trusts is the server's fingerprint at the sign-in, and at
    /// the sync a problem a person has to look at (`auth`, sign in again) that names no
    /// fingerprint, while the sync keeps trying.
    #[test]
    fn an_untrusted_certificate_names_its_server_and_asks_a_person() {
        let shown = Fingerprint([0xAB; 32]);
        assert_eq!(SignInError::imap(ImapError::Untrusted(shown)), SignInError::Untrusted(Service::Imap, shown));
        assert_eq!(SignInError::smtp(SmtpError::Untrusted(shown)), SignInError::Untrusted(Service::Smtp, shown));
        assert_eq!(SignInError::smtp(SmtpError::Tls), SignInError::Failed(Service::Smtp), "another TLS failure");

        let changed = MailError::from(ImapError::Untrusted(shown));
        assert!(matches!(changed, MailError::Untrusted(_)), "{changed:?}");
        assert_eq!(
            changed.response(),
            Response::Error {
                code: "auth".into(),
                message: tr("The certificate of the mail server changed. Check it in Server settings.").into()
            }
        );
        assert!(!changed.message().contains("AB:AB"), "the person compares it where they confirm it");
        assert!(changed.to_string().contains(&shown.to_string()), "the core's log has it");
        assert_eq!(changed.trouble(), Trouble::SignInNeeded);
        let mut status = Status::default();
        status.failed(&changed, Utc::now());
        assert!(matches!(status.health(Utc::now()), Health::Problem { trouble: Trouble::SignInNeeded, .. }));
    }

    /// Task M2.7: changing settings never changes where the password goes.
    #[tokio::test]
    async fn an_update_changes_settings_and_never_the_servers() {
        let dir = tempfile::tempdir().expect("temp dir");
        let secrets = MemoryTokens::default();
        // The reload after an update starts the sync: against the fake, never the network.
        let server = FakeImap::start(PASSWORD).await;
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &secrets, &[(&account, PASSWORD)]);
        let service = service_in(dir.path(), &secrets);

        let signed = service.update(&account.id, |a| {
            a.mail_settings.get_or_insert_with(MailSettings::default).signature = Some("Anna".into());
        });
        let updated = signed.await.expect("written").expect("found");
        assert_eq!(updated.mail_settings.and_then(|s| s.signature).as_deref(), Some("Anna"));
        for steer in [
            (|a: &mut Account| a.mail.as_mut().expect("mail").imap.host = "evil.example".into()) as fn(&mut Account),
            |a| a.mail.as_mut().expect("mail").caldav = Some("https://evil.example/".into()),
            |a| a.login_name = "someone".into(),
            |a| a.mail.as_mut().expect("mail").trusted_certificates = vec![format!("AB{}", ":CD".repeat(31))],
        ] {
            assert!(service.update(&account.id, steer).await.is_err());
        }
        assert_eq!(service.update("mail:bob@example.org", |_| {}).await, Ok(None));
        let stored = account::load_from(&accounts_file(dir.path())).expect("read");
        assert_eq!(stored[0].mail, account.mail, "the servers as they were");
        assert_eq!(
            service.password(&account).await.expect("read").map(|p| p.expose().to_string()).as_deref(),
            Some(PASSWORD)
        );
    }

    #[test]
    fn the_parts_of_a_mail_account_make_one_health() {
        let since = Utc::now();
        let problem = Health::Problem { trouble: Trouble::SignInRefused, since };
        assert_eq!(joined(Health::Fine, Health::Fine), Health::Fine);
        assert_eq!(joined(Health::Fine, Health::Unsure), Health::Unsure);
        assert_eq!(joined(Health::Fine, problem), problem);
        assert_eq!(joined(problem, Health::Unsure), problem);
        let failing = Health::Problem { trouble: Trouble::SyncFailing, since };
        assert_eq!(joined(problem, failing), problem, "the mail part's first");
        assert_eq!(SignInError::Refused(Service::Smtp).code(), "auth");
        assert!(SignInError::Refused(Service::Smtp).message().contains("SMTP"));
        assert_eq!(SignInError::caldav(&ProviderError::Offline), SignInError::Offline(Service::CalDav));
    }

    /// A folder listing that leaves `Sent` open between `Sent` and `INBOX.Gesendet` (task M2.8).
    pub(crate) fn sent_left_open() -> FolderList {
        let folder = |path: &str, name: &str| folders::RemoteFolder {
            path: path.into(),
            name: name.into(),
            delimiter: Some('.'),
            role: None,
            selectable: true,
        };
        FolderList {
            folders: vec![folder("Sent", "Sent"), folder("INBOX.Gesendet", "Gesendet")],
            open: vec![OpenRole { role: Role::Sent, candidates: vec!["Sent".into(), "INBOX.Gesendet".into()] }],
            created: Vec::new(),
        }
    }

    /// The account's view (task M2.8) holds what is stored and the open roles of the last folder
    /// listing, with the names to show; the next folder sync notes them anew.
    #[tokio::test]
    async fn the_view_shows_the_open_roles_of_the_last_folder_sync() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let account = mail_account("anna@example.org", &server.endpoint);
        let mailbox = mailbox_in(dir.path(), account, PASSWORD).await;
        let view = mailbox.info().mail.expect("a mail view");
        assert_eq!(
            (view.address.as_str(), &view.imap, view.open_roles.len()),
            ("anna@example.org", &server.endpoint, 0)
        );
        assert_eq!((view.mail.clone(), view.calendars.clone()), (ServiceState::default(), None), "before any sync");

        mailbox.note_folders(&sent_left_open());
        let view = mailbox.info().mail.expect("a mail view");
        let choice = |name: &str, path: &str| FolderChoice { name: name.into(), path: path.into() };
        assert_eq!(
            view.open_roles,
            [OpenRoleView {
                role: Role::Sent,
                candidates: vec![choice("Sent", "Sent"), choice("Gesendet", "INBOX.Gesendet")]
            }]
        );

        // The fake gives every role a folder of its own: after a folder sync nothing is open.
        sync::sync_account(&mailbox, MailSyncTrigger::Manual).await.expect("synced");
        assert!(mailbox.info().mail.expect("a mail view").open_roles.is_empty());
        assert!(!format!("{:?}", mailbox.info()).contains(PASSWORD));
    }

    #[test]
    fn failing_syncs_become_a_problem_after_a_while_and_a_refused_password_at_once() {
        let now = Utc::now();
        let mut status = Status::default();
        assert_eq!(status.health(now), Health::Unsure);
        status.failed(&MailError::Offline("gone".into()), now);
        assert_eq!(status.health(now), Health::Unsure);
        let later = now + SYNC_PROBLEM_AFTER + chrono::Duration::minutes(1);
        status.failed(&MailError::Offline("still gone".into()), later);
        assert_eq!(status.health(later), Health::Problem { trouble: Trouble::SyncFailing, since: now });
        status.failed(&MailError::Auth, later);
        assert_eq!(status.health(later), Health::Problem { trouble: Trouble::SignInRefused, since: later });
        status.synced(later);
        assert_eq!(status.health(later), Health::Fine);
    }

    /// Issue #1030: a "Retry" that failed is "tried again" only for the trouble it was tried for;
    /// another trouble starts anew, with its own time and no try of the one before.
    #[test]
    fn a_failed_retry_counts_only_for_the_trouble_it_was_tried_for() {
        let now = Utc::now();
        let later = now + chrono::Duration::minutes(5);
        let mut status = Status::default();
        status.failed(&MailError::Keychain, now);
        status.tried(Some(Trouble::PasswordUnreadable), &MailError::Keychain, now);
        assert_eq!(
            status.sign_in().map(|p| (p.kind, p.since, p.last_attempt)),
            Some((SignInKind::Unreadable, now, Some(now)))
        );
        status.failed(&MailError::Keychain, later);
        assert_eq!(status.sign_in().and_then(|p| p.last_attempt), Some(now), "the same trouble keeps its try");

        status.failed(&MailError::Auth, later);
        let problem = status.sign_in().expect("refused now");
        assert_eq!((problem.kind, problem.since, problem.last_attempt), (SignInKind::Refused, later, None));
        // A try for the unreadable password that ended refused is no "tried again" of the refusal.
        status.tried(Some(Trouble::PasswordUnreadable), &MailError::Auth, later);
        assert_eq!(status.sign_in().and_then(|p| p.last_attempt), None);
        status.tried(None, &MailError::Auth, later);
        assert_eq!(status.last_attempt, None, "nothing was wrong before the try");

        // A try that never reached the server says nothing about the refusal: no "refused again".
        status.tried(Some(Trouble::SignInRefused), &MailError::Offline("gone".into()), later);
        status.tried(Some(Trouble::SignInRefused), &MailError::Untrusted(Fingerprint([0; 32])), later);
        assert_eq!(status.sign_in().and_then(|p| p.last_attempt), None, "the server did not answer");
        status.tried(Some(Trouble::SignInRefused), &MailError::Auth, later);
        assert_eq!(status.sign_in().and_then(|p| p.last_attempt), Some(later), "refused again");
    }

    /// Issue #1030: a failed "Retry" answers `auth` only when the account shows how it ended (the
    /// windows leave `auth` to its line of times); one that left the problem as it was, or took it away
    /// for a trouble that is no sign-in problem, answers `error` with the core's words.
    #[test]
    fn a_failed_retry_answers_auth_only_when_the_account_shows_it() {
        let now = Utc::now();
        let refused = SignInProblem { kind: SignInKind::Refused, since: now, last_attempt: None };
        let again = SignInProblem { last_attempt: Some(now), ..refused.clone() };
        let other = SignInProblem { kind: SignInKind::Missing, since: now, last_attempt: None };
        assert!(shows_try(Some(&refused), Some(&again)), "refused again");
        assert!(shows_try(Some(&other), Some(&refused)), "another sign-in problem");
        assert!(!shows_try(Some(&refused), Some(&refused)), "left as it was");
        assert!(!shows_try(Some(&refused), None), "no sign-in problem any more");

        // Refused before, and the server's certificate changed meanwhile.
        let untrusted = RetryError { error: MailError::Untrusted(Fingerprint([0; 32])), shown: false };
        assert_eq!(
            untrusted.response(),
            Response::Error {
                code: "error".into(),
                message: tr("The certificate of the mail server changed. Check it in Server settings.").into()
            }
        );
        assert_eq!(RetryError { error: MailError::Auth, shown: true }.code(), "auth");
        assert_eq!(RetryError::from(MailError::Busy).code(), "busy");
        assert_eq!(RetryError::from(MailError::Offline("gone".into())).code(), "offline");
    }

    /// Issue #1030: the log tells a password the keychain did not give (`keychain`) from one the server
    /// refused (`auth`); the API keeps `auth` for both.
    #[test]
    fn the_log_names_the_keychain_where_the_api_says_auth() {
        assert_eq!((MailError::Keychain.log_code(), MailError::Keychain.code()), ("keychain", "auth"));
        assert_eq!(MailError::Auth.log_code(), "auth");
        assert_eq!(MailError::NoPassword.log_code(), "auth");
        assert_eq!(MailError::Offline("gone".into()).log_code(), "offline");
    }

    /// Issue #1030: no password was saved when the account started, so it has no worker; "Retry" finds one
    /// in the keychain now. The account starts anew with it and fetches, without another click.
    #[tokio::test]
    async fn a_password_found_by_retry_starts_an_account_that_had_none() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        server.add("INBOX", &fake::mail("After the password was found", 0, None), &[]);
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        tokens.inner.delete(&account).expect("password gone");
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await).map(|p| p.kind), Some(SignInKind::Missing));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(server.logins(), 0, "nothing runs without a password");

        tokens.inner.set(&account, &Secret::new(PASSWORD)).expect("saved meanwhile");
        service.retry_sign_in(&account.id, Reach::Suite).await.expect("read where it may ask");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 1, "one read that may ask");
        eventually("the mail of the started account", || async {
            subjects(&service, &account.id).await == ["After the password was found"]
                && sign_in_of(&info_of(&service, &account.id).await).is_none()
        })
        .await;
        assert!(server.logins() >= 1);
    }

    /// Issue #1030: no password saved, and the person declines the system's question: the problem
    /// stays as it was, so the answer says it (`error`, the core's words), not the line of times.
    #[tokio::test]
    async fn a_declined_keychain_without_a_password_is_said_by_the_answer() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        tokens.inner.delete(&account).expect("password gone");
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;
        let before = sign_in_of(&info_of(&service, &account.id).await).expect("missing");
        assert_eq!(before.kind, SignInKind::Missing);

        tokens.asking_failing.store(1, Ordering::SeqCst);
        let err = service.retry_sign_in(&account.id, Reach::Suite).await.expect_err("declined");
        assert_eq!(
            err.response(),
            Response::Error {
                code: "error".into(),
                message: tr("The password cannot be read from the keychain.").into()
            }
        );
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await), Some(before), "left as it was");
        assert_eq!(server.logins(), 0);
    }

    /// A keychain over `inner` whose quiet reads fail `failing` times first (as macOS while access is
    /// not allowed yet), and which counts the reads that may ask the person.
    #[derive(Clone, Default)]
    struct FlakyTokens {
        inner: MemoryTokens,
        failing: Arc<std::sync::atomic::AtomicUsize>,
        /// As `failing`, for the reads that may ask (the person said no).
        asking_failing: Arc<std::sync::atomic::AtomicUsize>,
        asking: Arc<std::sync::atomic::AtomicUsize>,
        quiet: Arc<std::sync::atomic::AtomicUsize>,
        /// How long a read that may ask takes, in milliseconds: the system's question open meanwhile.
        asking_for: Arc<std::sync::atomic::AtomicUsize>,
        /// How long a quiet read takes, in milliseconds.
        quiet_for: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl TokenStore for FlakyTokens {
        fn get(&self, account: &Account) -> Result<Option<Secret>, String> {
            self.asking.fetch_add(1, Ordering::SeqCst);
            let open = self.asking_for.load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(u64::try_from(open).unwrap_or(0)));
            let failed =
                self.asking_failing.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1));
            if failed.is_ok() {
                return Err("the person denied access".into());
            }
            self.inner.get(account)
        }

        fn get_quietly(&self, account: &Account) -> Result<Option<Secret>, String> {
            self.quiet.fetch_add(1, Ordering::SeqCst);
            let slow = self.quiet_for.load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(u64::try_from(slow).unwrap_or(0)));
            let failed = self.failing.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1));
            if failed.is_ok() {
                return Err("user interaction is not allowed".into());
            }
            self.inner.get(account)
        }

        fn set(&self, account: &Account, token: &Secret) -> Result<(), String> {
            self.inner.set(account, token)
        }

        fn delete(&self, account: &Account) -> Result<(), String> {
            self.inner.delete(account)
        }
    }

    /// The service on `dir` as [`service_in`], with the keychain `secrets`.
    fn service_with_tokens(dir: &Path, secrets: Arc<dyn TokenStore>) -> MailService {
        let dirs = MailDirs::new(&dir.join("data"), &dir.join("cache"));
        let connector = test_connector(PASSWORD, Arc::default());
        MailService::new(Some(accounts_file(dir)), secrets, Some(dirs), connector, TEST_TIMING)
    }

    fn sign_in_of(info: &AccountInfo) -> Option<SignInProblem> {
        info.mail.as_ref().and_then(|view| view.mail.sign_in.clone())
    }

    /// Issue #1030: a keychain that fails once leaves the account waiting with an unreadable
    /// password, then the worker reads it again quietly and the mail comes without a restart. No read
    /// may ask the person; a later failing read never stops the running account.
    #[tokio::test]
    async fn a_keychain_failing_once_is_read_again_quietly_without_a_restart() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        server.add("INBOX", &fake::mail("Waiting for the keychain", 0, None), &[]);
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        tokens.failing.store(1, Ordering::SeqCst);
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;

        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("a sign-in problem");
        assert_eq!(problem.kind, SignInKind::Unreadable);
        let (_, shown) = state_of(&info_of(&service, &account.id).await);
        assert_eq!(shown.as_deref(), Some(tr("The password cannot be read from the keychain.")));
        let checks = service.account_checks(Utc::now()).await.expect("loaded");
        assert!(matches!(checks[0].health, Health::Problem { trouble: Trouble::PasswordUnreadable, .. }), "{checks:?}");

        // The mail is stored before the sync that fetched it is noted: wait for both.
        eventually("the mail after the keychain gave the password", || async {
            subjects(&service, &account.id).await == ["Waiting for the keychain"]
                && sign_in_of(&info_of(&service, &account.id).await).is_none()
        })
        .await;
        assert!(tokens.quiet.load(Ordering::SeqCst) >= 2, "read again quietly");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 0, "no read that may ask");

        // A quiet read that fails later keeps the account as it runs. Both its connections first:
        // the sync's and the one waiting in IDLE.
        eventually("the inbox watched", || async { idling(&server) }).await;
        let logins = server.logins();
        tokens.failing.store(1, Ordering::SeqCst);
        service.reload().await;
        assert!(synced(&service, &account.id).await, "still the running account");
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await), None);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(server.logins(), logins, "not signed in anew");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 0);
    }

    /// Issue #1030: "Retry" without a readable password reads the keychain once where it may ask;
    /// read, the account fetches. With a refused password it signs in exactly once, and a refusal
    /// keeps the problem with the time of the try.
    #[tokio::test]
    async fn retrying_reads_the_keychain_once_or_signs_in_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        // Fails long enough that only the click heals it.
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;
        assert_eq!(server.logins(), 0);
        assert_eq!(
            service.retry_sign_in("mail:nobody@example.org", Reach::Suite).await.map_err(|e| e.code()),
            Err("not-found")
        );

        // The person says no first: tried again, still unreadable.
        tokens.asking_failing.store(1, Ordering::SeqCst);
        let err = service.retry_sign_in(&account.id, Reach::Suite).await.expect_err("denied");
        assert_eq!(err.code(), "auth");
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("still unreadable");
        assert_eq!(problem.kind, SignInKind::Unreadable);
        assert!(problem.last_attempt.is_some(), "tried again");

        service.retry_sign_in(&account.id, Reach::Suite).await.expect("read where it may ask");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 2, "one read that may ask per click");
        // Signed in with the answer: the trouble is over at once, not only after the first sync of
        // all folders, and no "tried again" from the try before stays.
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await), None);
        assert!(server.logins() >= 1, "signed in before the answer");
        eventually("synced after the click", || synced(&service, &account.id)).await;
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await), None);

        // A refused password: "Retry" is one sign-in, and the problem stays.
        let dir = tempfile::tempdir().expect("temp dir");
        let secrets = MemoryTokens::default();
        store_accounts(dir.path(), &secrets, &[(&account, "an old password")]);
        let service = service_in(dir.path(), &secrets);
        service.reload().await;
        eventually("refused", || async {
            sign_in_of(&info_of(&service, &account.id).await).is_some_and(|p| p.kind == SignInKind::Refused)
        })
        .await;
        let logins = server.logins();
        let err = service.retry_sign_in(&account.id, Reach::Suite).await.expect_err("refused again");
        assert_eq!(err.code(), "auth");
        assert_eq!(server.logins(), logins + 1, "exactly one sign-in");
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("still refused");
        assert_eq!(problem.kind, SignInKind::Refused);
        assert!(problem.last_attempt.is_some_and(|at| at >= problem.since));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(server.logins(), logins + 1, "nothing more on its own");
    }

    /// Issue #1030: "Retry" reaches only accounts the client's rights name (an agent's key): another one
    /// is `not-found`, and nothing is read. A second click while the first try waits for the system's
    /// question is `busy` and asks nothing more.
    #[tokio::test]
    async fn retry_is_not_found_out_of_reach_and_busy_while_a_try_runs() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = Arc::new(service_with_tokens(dir.path(), Arc::new(tokens.clone())));
        service.reload().await;

        let mut rights = torro_ipc::api::RightsTemplate::FullAccess.rights();
        rights.mail_accounts = torro_ipc::api::Selection::Only(vec!["mail:bernd@example.com".into()]);
        let err = service.retry_sign_in(&account.id, Reach::Client(&rights)).await.expect_err("out of reach");
        assert_eq!(err.code(), "not-found");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 0, "nothing read for it");
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("still unreadable");
        assert_eq!(problem.last_attempt, None, "no try noted");

        // The system's question stays open while the second click comes.
        tokens.asking_for.store(800, Ordering::SeqCst);
        let first = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.retry_sign_in(&id, Reach::Suite).await }
        });
        eventually("the system asks", || async { tokens.asking.load(Ordering::SeqCst) == 1 }).await;
        let err = service.retry_sign_in(&account.id, Reach::Suite).await.expect_err("a try runs");
        assert_eq!(
            err.response(),
            Response::Error {
                code: "busy".into(),
                message: tr("A sign-in of this account is being tried already.").into()
            }
        );
        first.await.expect("the first try ran").expect("read where it may ask");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 1, "one read that may ask, for the first click");
    }

    /// Issue #1030: a click on "Retry" while the worker reads the password quietly after its wait is no
    /// `busy` (no other retry runs): it waits for the worker's read and then tries as always.
    #[tokio::test]
    async fn retry_waits_for_the_quiet_read_of_the_worker() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        server.add("INBOX", &fake::mail("After the click", 0, None), &[]);
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD)]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await).map(|p| p.kind), Some(SignInKind::Unreadable));

        // The worker's next quiet read takes long; the click comes while it runs.
        tokens.quiet_for.store(500, Ordering::SeqCst);
        let quiet = tokens.quiet.load(Ordering::SeqCst);
        eventually("the worker reads quietly", || async { tokens.quiet.load(Ordering::SeqCst) > quiet }).await;
        service.retry_sign_in(&account.id, Reach::Suite).await.expect("waited for the worker, then read");
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 1, "the click read where it may ask");
        tokens.quiet_for.store(0, Ordering::SeqCst);
        eventually("the mail after the click", || async {
            subjects(&service, &account.id).await == ["After the click"]
                && sign_in_of(&info_of(&service, &account.id).await).is_none()
        })
        .await;
    }

    /// Issue #1030: once "Retry" read the password, every other account waiting for the keychain goes on
    /// at once (on macOS they share one entry and "Always Allow"), not only after its wait of up to 15
    /// minutes. The waits here are a minute: only the wake-up lets the other account fetch in time.
    #[tokio::test]
    async fn a_password_read_by_retry_wakes_the_other_accounts_waiting_for_the_keychain() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (server, other_server) = (FakeImap::start(PASSWORD).await, FakeImap::start(PASSWORD).await);
        other_server.add("INBOX", &fake::mail("After the other account's retry", 0, None), &[]);
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        let other = mail_account("bob@example.org", &other_server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, PASSWORD), (&other, PASSWORD)]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let dirs = MailDirs::new(&dir.path().join("data"), &dir.path().join("cache"));
        let timing = Timing { retry_first: Duration::from_secs(60), retry_max: Duration::from_secs(60), ..TEST_TIMING };
        let connector = test_connector(PASSWORD, Arc::default());
        let service =
            MailService::new(Some(accounts_file(dir.path())), Arc::new(tokens.clone()), Some(dirs), connector, timing);
        service.reload().await;
        for id in [&account.id, &other.id] {
            let problem = sign_in_of(&info_of(&service, id).await).expect("unreadable");
            assert_eq!(problem.kind, SignInKind::Unreadable);
        }

        // The person chooses "Always Allow": from now on quiet reads work too.
        tokens.failing.store(0, Ordering::SeqCst);
        service.retry_sign_in(&account.id, Reach::Suite).await.expect("read where it may ask");
        eventually("the other account fetched", || async {
            subjects(&service, &other.id).await == ["After the other account's retry"]
                && sign_in_of(&info_of(&service, &other.id).await).is_none()
        })
        .await;
        assert_eq!(tokens.asking.load(Ordering::SeqCst), 1, "the other account read quietly");
    }

    /// Issue #1030: a password read by "Retry" that the server refuses is a refusal from then on,
    /// new and not "tried again"; the one sign-in of the click is the only one.
    #[tokio::test]
    async fn a_password_read_by_retry_and_refused_becomes_a_new_refusal() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, "an old password")]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = service_with_tokens(dir.path(), Arc::new(tokens.clone()));
        service.reload().await;
        let before = sign_in_of(&info_of(&service, &account.id).await).expect("unreadable");
        assert_eq!(before.kind, SignInKind::Unreadable);

        let err = service.retry_sign_in(&account.id, Reach::Suite).await.expect_err("refused");
        assert_eq!(err.code(), "auth");
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("refused now");
        assert_eq!((problem.kind, problem.last_attempt), (SignInKind::Refused, None));
        assert!(problem.since >= before.since);
        assert_eq!(server.logins(), 1, "exactly one sign-in");
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(server.logins(), 1, "the worker does not sign in after the refusal");
    }

    /// Issue #1030: while "Retry" waits for the system's question, the worker's wait may end and its quiet
    /// read work (the person allowed access meanwhile). It neither reads nor signs in beside the retry:
    /// a refused password goes to the server once, with the retry's sign-in.
    #[tokio::test]
    async fn the_worker_never_signs_in_beside_a_retry_waiting_for_the_keychain() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, "an old password")]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = Arc::new(service_with_tokens(dir.path(), Arc::new(tokens.clone())));
        service.reload().await;
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await).map(|p| p.kind), Some(SignInKind::Unreadable));

        // The question stays open far longer than the worker's waits (at most 200 ms in the tests).
        tokens.asking_for.store(800, Ordering::SeqCst);
        let retry = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.retry_sign_in(&id, Reach::Suite).await }
        });
        eventually("the system asks", || async { tokens.asking.load(Ordering::SeqCst) == 1 }).await;
        let quiet = tokens.quiet.load(Ordering::SeqCst);
        // The person allows access while the question is open: a quiet read would work now.
        tokens.failing.store(0, Ordering::SeqCst);
        let err = retry.await.expect("the retry ran").expect_err("refused");
        assert_eq!(err.code(), "auth");
        assert_eq!(tokens.quiet.load(Ordering::SeqCst), quiet, "no quiet read while the retry ran");
        assert_eq!(server.logins(), 1, "the retry's sign-in is the only one");
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(server.logins(), 1, "and the worker does not sign in after it");
        let problem = sign_in_of(&info_of(&service, &account.id).await).expect("refused now");
        assert_eq!(problem.kind, SignInKind::Refused);
    }

    /// How many sign-ins reached `server`, also those it has not answered yet.
    fn logins_sent(server: &FakeImap) -> usize {
        server.lines().iter().filter(|line| line.contains(" LOGIN ")).count()
    }

    /// Issue #1030: while the server has not answered the sign-in of "Retry" with the password it just
    /// read, nothing else signs in with that password: not the worker, not a command, not a session of
    /// its own, not SMTP. They wait for the verdict and stop at the refusal, so the refused password
    /// reaches the server once.
    #[tokio::test]
    async fn nothing_signs_in_beside_the_sign_in_of_a_retry() {
        let dir = tempfile::tempdir().expect("temp dir");
        let server = FakeImap::start(PASSWORD).await;
        let tokens = FlakyTokens::default();
        let account = mail_account("anna@example.org", &server.endpoint);
        store_accounts(dir.path(), &tokens.inner, &[(&account, "an old password")]);
        tokens.failing.store(usize::MAX, Ordering::SeqCst);
        let service = Arc::new(service_with_tokens(dir.path(), Arc::new(tokens.clone())));
        service.reload().await;
        assert_eq!(sign_in_of(&info_of(&service, &account.id).await).map(|p| p.kind), Some(SignInKind::Unreadable));

        server.hold_logins(true);
        let retry = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.retry_sign_in(&id, Reach::Suite).await }
        });
        eventually("the retry signs in", || async { logins_sent(&server) == 1 }).await;
        let command = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.command(&id).await.map(|_| ()) }
        });
        let own = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.own_session(&id).await.map(|_| ()) }
        });
        let smtp = tokio::spawn({
            let (service, id) = (Arc::clone(&service), account.id.clone());
            async move { service.smtp(&id).await.map(|_| ()) }
        });
        // Longer than the worker's waits (at most 200 ms in the tests): it is up and trying meanwhile.
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(logins_sent(&server), 1, "only the retry's sign-in reached the server");
        assert!(!command.is_finished() && !own.is_finished() && !smtp.is_finished(), "they wait for the verdict");

        server.hold_logins(false);
        let err = retry.await.expect("the retry ran").expect_err("refused");
        assert_eq!(err.code(), "auth");
        for waited in [command, own, smtp] {
            assert!(matches!(waited.await.expect("ran"), Err(MailError::Auth)), "stopped at the refusal");
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!((logins_sent(&server), server.logins()), (1, 1), "the refused password went to the server once");
    }

    /// Issue #318: a sync leaves alone the flags of a message whose change is open, or began or
    /// ended while it ran; one that ended before it started is the server's again.
    #[test]
    fn a_sync_holds_flag_changes_that_are_open_or_ended_while_it_ran() {
        let mut underway = FlagsUnderway::default();
        underway.begin("f:inbox", &[1, 2]);
        underway.begin("f:inbox", &[1]);
        underway.end("f:inbox", &[2]);
        underway.begin("f:archive", &[1]);
        underway.end("f:archive", &[1]);
        underway.sync_started("f:inbox");
        assert!(underway.held("f:inbox", 1), "begun before the sync and still open");
        assert!(!underway.held("f:inbox", 2), "begun and ended before the sync");
        assert!(underway.held("f:archive", 1), "another folder's sync has not started");
        assert!(!underway.held("f:inbox", 3));

        underway.end("f:inbox", &[1]);
        assert!(underway.held("f:inbox", 1), "one change of it is still open");
        underway.end("f:inbox", &[1]);
        assert!(underway.held("f:inbox", 1), "ended while the sync ran");
        underway.begin("f:inbox", &[4]);
        underway.end("f:inbox", &[4]);
        assert!(underway.held("f:inbox", 4), "begun and ended while the sync ran");
        underway.sync_started("f:inbox");
        assert!(!underway.held("f:inbox", 1) && !underway.held("f:inbox", 4), "the next sync sees them");
    }
}
