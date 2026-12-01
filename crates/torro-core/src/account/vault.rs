//! Where the account secrets live in the system keychain, and that it is asked as little as
//! possible (task X.13 in `docs/tasks/plattformen.md`).
//!
//! macOS asks for the keychain password once per entry and reading program unless the person
//! chooses "Always Allow", and the core's services read the same secret each for themselves. So:
//!
//! - **Bundled** (macOS): every account secret sits in one entry, [`VAULT_ENTRY`], as JSON
//!   ([`Contents`]). It is read once per process and then kept in memory; a change is made in
//!   memory and written in one go. An entry from before (one per account, named after its id) is
//!   moved into the vault the first time its secret is asked for, and then deleted. A vault that
//!   cannot be read or understood is never overwritten: every call fails until it can be read.
//! - **One entry per account** (Linux, Windows): the Windows Credential Manager holds at most 2560
//!   bytes per entry, too little for many secrets. Each secret is still read only once per
//!   process.
//!
//! The keychain itself is a [`Keychain`], so the logic is tested with a map instead of the
//! person's keychain.
//!
//! **Reading quietly** (issue #1030): [`Vault::get_quietly`] reads without letting the keychain ask
//! the person (on macOS the "allow access" prompt), so a service can read a password again in the
//! background as often as it needs. When the keychain would have to ask, the read fails and nothing
//! is kept: the next read, quiet or not, goes to the keychain again.
//!
//! **One access at a time** ([`with_keychain`]): on macOS the quiet read switches the keychain's
//! prompts off for the whole process. Every access of this process to the system keychain therefore
//! goes through one lock, so no other read or write runs while they are off and fails with "User
//! interaction is not allowed".

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// The keychain account of the bundled vault, under the suite's keychain service. Reserved: no
/// account id may be this ([`super::is_reserved_id`]).
pub const VAULT_ENTRY: &str = "torro-vault";

/// The version of [`Contents`] this code writes and reads.
const VERSION: u32 = 1;

/// The one access to the system keychain at a time ([`with_keychain`]).
static KEYCHAIN: Mutex<()> = Mutex::new(());

/// Runs `access`, one call of the system keychain (`keyring`, `security_framework`), while no other
/// access of this process runs: a quiet read on macOS switches the keychain's prompts off for the
/// whole process for as long as it runs ([`SystemKeychain`]), and another access meanwhile would fail
/// instead of asking. Every keychain access of the process goes through here, the account secrets'
/// ([`SystemKeychain`]) as the client keys' and TorroMail's passwords.
///
/// Not reentrant: `access` must not call it again, nor take a lock that is held around a call of it
/// (such as the account secrets' lock, which the vault holds while it reads); it only talks to the
/// keychain.
pub fn with_keychain<T>(access: impl FnOnce() -> T) -> T {
    let _one = KEYCHAIN.lock().unwrap_or_else(PoisonError::into_inner);
    access()
}

/// The entries of one keychain service, by keychain account. Errors never contain a secret.
pub trait Keychain: Send {
    /// The value under `account`; `Ok(None)` when there is no such entry.
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    /// [`Keychain::get`] without asking the person: where the keychain would show a prompt, this
    /// fails instead. Keychains that never ask read as [`Keychain::get`] does.
    fn get_quietly(&self, account: &str) -> Result<Option<String>, String> {
        self.get(account)
    }
    /// Stores `value` under `account`, replacing what was there.
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    /// Removes the entry of `account`; a missing entry is fine.
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// What the bundled vault holds, as written to the keychain.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Contents {
    version: u32,
    secrets: BTreeMap<String, String>,
}

/// The account secrets on top of a [`Keychain`], bundled or one entry per account.
pub struct Vault<K: Keychain> {
    keychain: K,
    bundled: bool,
    /// Bundled: the vault's secrets once read; `None` before (or while it cannot be read).
    secrets: Option<BTreeMap<String, String>>,
    /// Bundled: ids whose entry from before the vault was looked for already in this process.
    looked_up: HashSet<String>,
    /// One entry per account: what this process has read or written, `None` for "no entry".
    cache: HashMap<String, Option<String>>,
}

impl<K: Keychain> Vault<K> {
    /// A vault over `keychain`; `bundled` keeps every secret in [`VAULT_ENTRY`].
    pub fn new(keychain: K, bundled: bool) -> Vault<K> {
        Vault { keychain, bundled, secrets: None, looked_up: HashSet::new(), cache: HashMap::new() }
    }

    /// The secret of account `id`, `None` when there is none.
    pub fn get(&mut self, id: &str) -> Result<Option<String>, String> {
        self.read(id, false)
    }

    /// [`Vault::get`] without a keychain prompt ([`Keychain::get_quietly`]): what was read before is
    /// answered from memory, anything else fails where the keychain would ask. A failed read keeps
    /// nothing, so a later one tries again.
    pub fn get_quietly(&mut self, id: &str) -> Result<Option<String>, String> {
        self.read(id, true)
    }

    /// [`Vault::get`], `quietly` as [`Vault::get_quietly`].
    fn read(&mut self, id: &str, quietly: bool) -> Result<Option<String>, String> {
        if !self.bundled {
            if let Some(known) = self.cache.get(id) {
                return Ok(known.clone());
            }
            let read = self.ask(id, quietly)?;
            self.cache.insert(id.to_string(), read.clone());
            return Ok(read);
        }
        if let Some(secret) = self.loaded(quietly)?.get(id) {
            return Ok(Some(secret.clone()));
        }
        if !self.looked_up.insert(id.to_string()) {
            return Ok(None);
        }
        // An entry from before the vault: move it in, then remove it. One that cannot be read now
        // is looked for again next time.
        let old = match self.ask(id, quietly) {
            Ok(Some(old)) => old,
            Ok(None) => return Ok(None),
            Err(err) => {
                self.looked_up.remove(id);
                return Err(err);
            }
        };
        self.store(id, Some(old.clone()))?;
        self.forget_old(id);
        Ok(Some(old))
    }

    /// The keychain's entry `account`, `quietly` without a prompt.
    fn ask(&self, account: &str, quietly: bool) -> Result<Option<String>, String> {
        if quietly { self.keychain.get_quietly(account) } else { self.keychain.get(account) }
    }

    /// Stores `secret` for account `id`.
    pub fn set(&mut self, id: &str, secret: &str) -> Result<(), String> {
        if !self.bundled {
            self.keychain.set(id, secret)?;
            self.cache.insert(id.to_string(), Some(secret.to_string()));
            return Ok(());
        }
        self.store(id, Some(secret.to_string()))?;
        // A stale entry from before must not come back through `get` later.
        self.looked_up.insert(id.to_string());
        self.forget_old(id);
        Ok(())
    }

    /// Removes the secret of account `id`; a missing one is fine.
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        if !self.bundled {
            self.keychain.delete(id)?;
            self.cache.insert(id.to_string(), None);
            return Ok(());
        }
        self.store(id, None)?;
        self.looked_up.insert(id.to_string());
        self.forget_old(id);
        Ok(())
    }

    /// Removes the entry of `id` from before the vault, if there is one. The secret is already
    /// safe in the vault, so a failure is only reported.
    fn forget_old(&self, id: &str) {
        if let Err(err) = self.keychain.delete(id) {
            eprintln!("torro: the old keychain entry of {id} stays: {err}");
        }
    }

    /// The vault's secrets, read from the keychain the first time (`quietly` without a prompt).
    fn loaded(&mut self, quietly: bool) -> Result<&BTreeMap<String, String>, String> {
        let secrets = match self.secrets.take() {
            Some(secrets) => secrets,
            None => match self.ask(VAULT_ENTRY, quietly)? {
                None => BTreeMap::new(),
                Some(text) => parse(&text)?,
            },
        };
        Ok(self.secrets.insert(secrets))
    }

    /// Sets (`Some`) or removes (`None`) the secret of `id` and writes the vault. When the write
    /// fails, the vault in memory stays as it was.
    fn store(&mut self, id: &str, secret: Option<String>) -> Result<(), String> {
        let mut secrets = self.loaded(false)?.clone();
        let changed = match secret {
            Some(secret) => secrets.insert(id.to_string(), secret.clone()).as_ref() != Some(&secret),
            None => secrets.remove(id).is_some(),
        };
        if changed {
            let text = serde_json::to_string(&Contents { version: VERSION, secrets: secrets.clone() })
                .map_err(|_| "the vault could not be written".to_string())?;
            self.keychain.set(VAULT_ENTRY, &text)?;
        }
        self.secrets = Some(secrets);
        Ok(())
    }
}

/// The secrets of a vault as stored; an error (never with the contents) when it is not ours.
fn parse(text: &str) -> Result<BTreeMap<String, String>, String> {
    let contents: Contents =
        serde_json::from_str(text).map_err(|_| "the keychain vault is damaged; it is left as it is".to_string())?;
    if contents.version != VERSION {
        return Err(format!("the keychain vault has version {}; this version reads {VERSION}", contents.version));
    }
    Ok(contents.secrets)
}

/// The system keychain under one service: Keychain on macOS, Secret Service on Linux, Credential
/// Manager on Windows.
pub struct SystemKeychain {
    pub service: &'static str,
}

impl SystemKeychain {
    fn entry(&self, account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(self.service, account).map_err(|err| err.to_string())
    }

    /// The entry `account`, read without taking the lock: for callers that hold it ([`with_keychain`]).
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        match self.entry(account)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(err.to_string()),
        }
    }
}

/// Each call is one access of the keychain at a time ([`with_keychain`]).
impl Keychain for SystemKeychain {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        with_keychain(|| self.read(account))
    }

    /// On macOS with the keychain's prompts switched off for this one read
    /// (`SecKeychainSetUserInteractionAllowed`): a read that would ask fails at once. The switch
    /// holds for the whole process, so it is on only while this read runs, inside the one lock of
    /// every keychain access ([`with_keychain`]): no other read or write of the process runs
    /// meanwhile. Elsewhere [`Keychain::get`]: the Secret Service on Linux may still ask to unlock.
    #[cfg(target_os = "macos")]
    fn get_quietly(&self, account: &str) -> Result<Option<String>, String> {
        use security_framework::os::macos::keychain::SecKeychain;
        with_keychain(|| {
            let _quiet = SecKeychain::disable_user_interaction().map_err(|err| err.to_string())?;
            self.read(account)
        })
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        with_keychain(|| self.entry(account)?.set_password(value).map_err(|err| err.to_string()))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        with_keychain(|| match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Issue #1030: keychain accesses of the process never overlap, so none runs while a quiet read
    /// has the prompts switched off; the lock is free again after each, also after one that panicked.
    #[test]
    fn keychain_accesses_run_one_at_a_time() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let inside = Arc::new(AtomicBool::new(false));
        let overlaps = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (inside, overlaps) = (Arc::clone(&inside), Arc::clone(&overlaps));
                std::thread::spawn(move || {
                    for _ in 0..50 {
                        with_keychain(|| {
                            if inside.swap(true, Ordering::SeqCst) {
                                overlaps.fetch_add(1, Ordering::SeqCst);
                            }
                            std::thread::yield_now();
                            inside.store(false, Ordering::SeqCst);
                        });
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("the thread ran");
        }
        assert_eq!(overlaps.load(Ordering::SeqCst), 0);
        let panicked = std::thread::spawn(|| with_keychain(|| panic!("a keychain call failed hard"))).join();
        assert!(panicked.is_err());
        assert_eq!(with_keychain(|| 7), 7, "usable after a panic");
    }

    /// A keychain in memory that counts reads and can be told to refuse writes, or to refuse reads
    /// that may not ask (as macOS does while access is not allowed yet).
    #[derive(Clone, Default)]
    struct Memory {
        entries: Arc<Mutex<BTreeMap<String, String>>>,
        reads: Arc<Mutex<Vec<String>>>,
        refuse_writes: Arc<Mutex<bool>>,
        refuse_quiet: Arc<Mutex<bool>>,
    }

    impl Memory {
        fn with(entries: &[(&str, &str)]) -> Memory {
            let memory = Memory::default();
            for (account, value) in entries {
                memory.lock().insert(account.to_string(), value.to_string());
            }
            memory
        }
        fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
            self.entries.lock().expect("entries")
        }
        fn reads(&self) -> Vec<String> {
            self.reads.lock().expect("reads").clone()
        }
        fn vault(&self) -> BTreeMap<String, String> {
            parse(self.lock().get(VAULT_ENTRY).expect("a vault")).expect("readable")
        }
    }

    impl Keychain for Memory {
        fn get(&self, account: &str) -> Result<Option<String>, String> {
            self.reads.lock().expect("reads").push(account.to_string());
            Ok(self.lock().get(account).cloned())
        }
        fn get_quietly(&self, account: &str) -> Result<Option<String>, String> {
            self.reads.lock().expect("reads").push(format!("quietly {account}"));
            if *self.refuse_quiet.lock().expect("flag") {
                return Err("user interaction is not allowed".into());
            }
            Ok(self.lock().get(account).cloned())
        }
        fn set(&self, account: &str, value: &str) -> Result<(), String> {
            if *self.refuse_writes.lock().expect("flag") {
                return Err("refused".into());
            }
            self.lock().insert(account.to_string(), value.to_string());
            Ok(())
        }
        fn delete(&self, account: &str) -> Result<(), String> {
            self.lock().remove(account);
            Ok(())
        }
    }

    #[test]
    fn many_accounts_cost_one_read() {
        let keychain = Memory::default();
        let mut vault = Vault::new(keychain.clone(), true);
        vault.set("nextcloud:anna@cloud", "app-password").expect("set");
        vault.set("github:anna", "token").expect("set");
        let mut fresh = Vault::new(keychain.clone(), true);
        keychain.reads.lock().expect("reads").clear();
        for _ in 0..5 {
            assert_eq!(fresh.get("nextcloud:anna@cloud").expect("get").as_deref(), Some("app-password"));
            assert_eq!(fresh.get("github:anna").expect("get").as_deref(), Some("token"));
        }
        assert_eq!(keychain.reads(), [VAULT_ENTRY], "one read of the vault, nothing else");
        assert_eq!(keychain.lock().len(), 1, "only the vault entry");
    }

    #[test]
    fn entries_from_before_move_into_the_vault() {
        let keychain = Memory::with(&[("nextcloud:anna@cloud", "old-password")]);
        let mut vault = Vault::new(keychain.clone(), true);
        assert_eq!(vault.get("nextcloud:anna@cloud").expect("get").as_deref(), Some("old-password"));
        assert_eq!(keychain.vault().get("nextcloud:anna@cloud").map(String::as_str), Some("old-password"));
        assert!(!keychain.lock().contains_key("nextcloud:anna@cloud"), "the old entry is gone");
        // A missing secret is looked for in the old place once per process.
        assert_eq!(vault.get("github:nobody").expect("get"), None);
        assert_eq!(vault.get("github:nobody").expect("get"), None);
        assert_eq!(keychain.reads().iter().filter(|r| *r == "github:nobody").count(), 1);
    }

    #[test]
    fn set_and_delete_write_the_vault_and_clear_old_entries() {
        let keychain = Memory::with(&[("caldav:anna@dav", "stale")]);
        let mut vault = Vault::new(keychain.clone(), true);
        vault.set("caldav:anna@dav", "new").expect("set");
        assert!(!keychain.lock().contains_key("caldav:anna@dav"), "the stale entry cannot come back");
        assert_eq!(vault.get("caldav:anna@dav").expect("get").as_deref(), Some("new"));
        vault.delete("caldav:anna@dav").expect("delete");
        assert_eq!(vault.get("caldav:anna@dav").expect("get"), None);
        assert!(keychain.vault().is_empty());
        vault.delete("never:there").expect("deleting nothing is fine");
    }

    #[test]
    fn a_failed_write_leaves_the_vault_as_it_was() {
        let keychain = Memory::default();
        let mut vault = Vault::new(keychain.clone(), true);
        vault.set("github:anna", "token").expect("set");
        *keychain.refuse_writes.lock().expect("flag") = true;
        assert!(vault.set("github:anna", "other").is_err());
        assert!(vault.delete("github:anna").is_err());
        assert_eq!(vault.get("github:anna").expect("get").as_deref(), Some("token"));
        assert_eq!(keychain.vault().get("github:anna").map(String::as_str), Some("token"));
    }

    #[test]
    fn a_vault_it_cannot_read_is_never_overwritten() {
        for text in ["not json", r#"{"version": 2, "secrets": {}}"#] {
            let keychain = Memory::with(&[(VAULT_ENTRY, text)]);
            let mut vault = Vault::new(keychain.clone(), true);
            let err = vault.get("github:anna").expect_err("unreadable");
            assert!(!err.contains("not json"), "errors never show the contents: {err}");
            assert!(vault.set("github:anna", "token").is_err());
            assert!(vault.delete("github:anna").is_err());
            assert_eq!(keychain.lock().get(VAULT_ENTRY).map(String::as_str), Some(text));
        }
    }

    /// Issue #1030: a quiet read that the keychain refuses keeps nothing, so the next one (quiet or
    /// asking) goes to the keychain again; once read, quiet reads answer from memory.
    #[test]
    fn a_refused_quiet_read_is_tried_again_and_then_kept() {
        let keychain = Memory::with(&[("github:anna", "old-token")]);
        *keychain.refuse_quiet.lock().expect("flag") = true;
        let mut vault = Vault::new(keychain.clone(), true);
        assert!(vault.get_quietly("github:anna").is_err(), "the vault cannot be read without asking");
        assert!(vault.get_quietly("github:anna").is_err());
        assert_eq!(keychain.reads(), [format!("quietly {VAULT_ENTRY}"), format!("quietly {VAULT_ENTRY}")]);
        *keychain.refuse_quiet.lock().expect("flag") = false;
        assert_eq!(vault.get_quietly("github:anna").expect("read").as_deref(), Some("old-token"));
        keychain.reads.lock().expect("reads").clear();
        assert_eq!(vault.get_quietly("github:anna").expect("kept").as_deref(), Some("old-token"));
        assert!(keychain.reads().is_empty(), "answered from memory: {:?}", keychain.reads());

        // An entry from before the vault that cannot be read quietly is looked for again.
        let keychain = Memory::with(&[(VAULT_ENTRY, r#"{"version": 1, "secrets": {}}"#), ("caldav:bob", "pw")]);
        let mut vault = Vault::new(keychain.clone(), true);
        vault.get("other").expect("the vault is read");
        *keychain.refuse_quiet.lock().expect("flag") = true;
        assert!(vault.get_quietly("caldav:bob").is_err());
        assert_eq!(vault.get("caldav:bob").expect("asked").as_deref(), Some("pw"), "not taken for missing");

        // One entry per account: a refused quiet read is not kept as "no entry".
        let keychain = Memory::with(&[("github:anna", "token")]);
        *keychain.refuse_quiet.lock().expect("flag") = true;
        let mut vault = Vault::new(keychain.clone(), false);
        assert!(vault.get_quietly("github:anna").is_err());
        assert_eq!(vault.get("github:anna").expect("asked").as_deref(), Some("token"));
    }

    #[test]
    fn one_entry_per_account_is_read_once_per_process() {
        let keychain = Memory::with(&[("github:anna", "token")]);
        let mut vault = Vault::new(keychain.clone(), false);
        for _ in 0..3 {
            assert_eq!(vault.get("github:anna").expect("get").as_deref(), Some("token"));
            assert_eq!(vault.get("github:nobody").expect("get"), None);
        }
        assert_eq!(keychain.reads(), ["github:anna", "github:nobody"]);
        vault.set("github:anna", "new").expect("set");
        assert_eq!(keychain.lock().get("github:anna").map(String::as_str), Some("new"));
        assert_eq!(vault.get("github:anna").expect("get").as_deref(), Some("new"));
        vault.delete("github:anna").expect("delete");
        assert_eq!(vault.get("github:anna").expect("get"), None);
        assert!(!keychain.lock().contains_key(VAULT_ENTRY), "no vault entry in this mode");
    }
}
