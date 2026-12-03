//! The app lock: a passphrase, set on first run, guards every action.
//!
//! Only an Argon2id hash of the passphrase is kept, in `~/.config/ctfdeck/auth.hash` (0600, in a 0700
//! folder). While locked, [`Service::call`](crate::Service::call) refuses everything but the commands in
//! [`AUTH_COMMANDS`]. The lock is in memory: every start of the program begins locked.
//!
//! Failed attempts are counted in `auth.state` (0600), so a restart does not reset them: after 3 failures
//! each further attempt waits 2, 4, 8 ... seconds, at most 15 minutes. Every lock, unlock and failure goes
//! to the security log (`<data>/security.log`, 0600). The passphrase itself is never logged or echoed.
//!
//! Others (the guard) lock the app with [`Auth::lock_now`] or [`Service::lock_now`](crate::Service::lock_now).
//!
//! Recovery from a forgotten passphrase: close Phantom, delete `auth.hash` and `auth.state`. Nothing is
//! encrypted with the passphrase, so no data is lost.

use password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use deck_core::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Commands the lock itself answers. Everything else is refused while locked.
pub const AUTH_COMMANDS: [&str; 7] =
    ["auth_status", "auth_activity", "lock", "unlock", "set_passphrase", "change_passphrase", "set_idle_minutes"];
/// What a paired machine may send of those: it may see or close the lock, never open or change it.
const REMOTE_AUTH_COMMANDS: [&str; 2] = ["auth_status", "lock"];

/// Things only a person does, which count as activity when a paired computer asks for them (the
/// owner's choice, 3 December 2026). Reading is not here: a connected window polls `workspace`
/// by itself, and that must never keep this computer unlocked.
const PAIRED_ACTIVITY: [&str; 6] = ["ask", "decide", "verify_target", "create_challenge", "stop", "cancel_reply"];

/// Every refusal because of the lock starts with this, so the window can recognise it.
pub const LOCKED: &str = "locked: Phantom is locked";

pub const DEFAULT_IDLE_MINUTES: u32 = 15;
const IDLE_RANGE: std::ops::RangeInclusive<u32> = 1..=240;
/// Failures that cost nothing; each one after these doubles the wait.
const FREE_FAILURES: u32 = 3;
const MAX_WAIT_S: u64 = 15 * 60;
const MIN_PASSPHRASE: usize = 8;
const MAX_PASSPHRASE: usize = 1024;

/// Whether `command` is one the lock answers itself (and so is never forwarded to a paired host).
pub fn is_auth_command(command: &str) -> bool {
    AUTH_COMMANDS.contains(&command)
}

/// Seconds to wait before the next attempt, after `failures` failures in a row.
pub fn wait_after(failures: u32) -> u64 {
    if failures < FREE_FAILURES {
        return 0;
    }
    let doublings = failures - FREE_FAILURES + 1;
    if doublings >= 10 { MAX_WAIT_S } else { (1u64 << doublings).min(MAX_WAIT_S) }
}

/// One line in the security log, `<data>/security.log` (0600). Only facts Phantom produced itself go in:
/// never a typed passphrase, never text from a challenge or a remote caller.
pub fn log_event(data: &Path, event: &str, detail: &str) {
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(data)?;
        let path = data.join("security.log");
        let mut file = OpenOptions::new().create(true).append(true).mode(0o600).open(&path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        let clean = |s: &str| s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
        writeln!(file, "{} {} {}", deck_core::store::now() / 1000, clean(event), clean(detail))
    };
    if let Err(e) = write() {
        eprintln!("cannot write the security log: {e}");
    }
}

/// Counters kept across restarts, in `auth.state`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
struct Saved {
    failures: u32,
    /// Unix milliseconds before which no attempt is checked.
    wait_until: i64,
    idle_minutes: u32,
}

impl Default for Saved {
    fn default() -> Self {
        Self { failures: 0, wait_until: 0, idle_minutes: DEFAULT_IDLE_MINUTES }
    }
}

#[derive(Clone, Debug)]
enum Hash {
    /// First run: a passphrase must be set.
    Missing,
    Set(String),
    /// The file exists but cannot be used. Stays locked: a damaged file is never a way in.
    Broken(String),
}

struct Inner {
    hash: Hash,
    locked: bool,
    /// Unix milliseconds of the last real input in the window.
    active_at: i64,
    reason: String,
    saved: Saved,
    /// False only for in-process programs (`Service::open_unlocked`), which have no window to be idle in.
    idle_lock: bool,
}

pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub struct Auth {
    config: PathBuf,
    data: PathBuf,
    inner: Mutex<Inner>,
    /// One passphrase check at a time, so parallel attempts cannot all slip past the wait.
    attempt: Mutex<()>,
    clock: Clock,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn hasher() -> Argon2<'static> {
    // Tests use small parameters so they stay fast; the program uses the crate's recommended ones.
    let params = if cfg!(test) { Params::new(64, 1, 1, None) } else { Ok(Params::default()) };
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params.unwrap_or_default())
}

fn read_hash(file: &Path) -> Hash {
    match fs::read_to_string(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => Hash::Missing,
        Err(e) => Hash::Broken(format!("cannot read {}: {e}", file.display())),
        Ok(text) => match PasswordHash::new(text.trim()) {
            Ok(h) if h.algorithm.as_str() == "argon2id" => Hash::Set(text.trim().to_string()),
            _ => Hash::Broken(format!("{} is not an Argon2id hash", file.display())),
        },
    }
}

fn check_passphrase(p: &str) -> Result<()> {
    if p.chars().count() < MIN_PASSPHRASE {
        return Err(format!("use at least {MIN_PASSPHRASE} characters").into());
    }
    if p.len() > MAX_PASSPHRASE {
        return Err("that passphrase is too long".into());
    }
    Ok(())
}

/// Write `text` to `file` with mode 0600, only readable by the owner from its first byte.
fn write_private(file: &Path, text: &str, replace: bool) -> Result<()> {
    if replace {
        // Its own temporary name per file (`auth.hash.new`, `auth.state.new`), so two writes never mix.
        let mut name = file.file_name().ok_or("not a file name")?.to_os_string();
        name.push(".new");
        let tmp = file.with_file_name(name);
        let _ = fs::remove_file(&tmp);
        let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, file)?;
    } else {
        let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    Ok(())
}

impl Auth {
    /// The lock for the program: `config` is `~/.config/ctfdeck`, `data` holds the security log.
    pub fn open(config: PathBuf, data: PathBuf) -> Self {
        Self::with_clock(config, data, Arc::new(deck_core::store::now))
    }

    pub fn with_clock(config: PathBuf, data: PathBuf, clock: Clock) -> Self {
        let hash = read_hash(&config.join("auth.hash"));
        let saved = fs::read_to_string(config.join("auth.state"))
            .ok()
            .and_then(|t| serde_json::from_str::<Saved>(&t).ok())
            .map(|mut s| {
                if !IDLE_RANGE.contains(&s.idle_minutes) {
                    s.idle_minutes = DEFAULT_IDLE_MINUTES;
                }
                s
            })
            .unwrap_or_default();
        if let Hash::Broken(why) = &hash {
            log_event(&data, "hash-unusable", why);
        }
        let reason = match hash {
            Hash::Missing => "set a passphrase",
            _ => "started",
        };
        Self {
            config,
            data,
            inner: Mutex::new(Inner { hash, locked: true, active_at: 0, reason: reason.into(), saved, idle_lock: true }),
            attempt: Mutex::new(()),
            clock,
        }
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    fn save(&self, saved: &Saved) {
        let write = || -> Result<()> {
            self.make_folder()?;
            write_private(&self.config.join("auth.state"), &serde_json::to_string(saved)?, true)
        };
        if let Err(e) = write() {
            log_event(&self.data, "state-not-saved", &e.to_string());
        }
    }

    fn make_folder(&self) -> Result<()> {
        fs::create_dir_all(&self.config)?;
        fs::set_permissions(&self.config, fs::Permissions::from_mode(0o700))?;
        Ok(())
    }

    /// Locks if the window has been idle too long. The caller holds `inner`.
    fn expire(&self, inner: &mut Inner) {
        if inner.locked || !inner.idle_lock {
            return;
        }
        let idle = self.now().saturating_sub(inner.active_at);
        if idle > i64::from(inner.saved.idle_minutes) * 60_000 {
            inner.locked = true;
            inner.reason = format!("idle for {} min", inner.saved.idle_minutes);
            log_event(&self.data, "lock", &inner.reason);
        }
    }

    /// Whether actions are refused now. Applies the idle timeout. Before a passphrase is set this is true.
    pub fn is_locked(&self) -> bool {
        let mut inner = lock(&self.inner);
        self.expire(&mut inner);
        inner.locked
    }

    /// Lock at once. `reason` is shown on the lock screen and logged: pass Phantom's own words (a rule
    /// name, a count), never text an attacker could have chosen. Already locked: the reason is replaced
    /// and logged all the same, so a guard detection is never hidden behind an idle lock.
    pub fn lock_now(&self, reason: &str) {
        let mut inner = lock(&self.inner);
        let was = if inner.locked { " (already locked)" } else { "" };
        inner.locked = true;
        inner.reason = reason.chars().take(200).collect();
        log_event(&self.data, "lock", &format!("{}{was}", inner.reason));
    }

    /// Failed attempts in a row since the last success, for the guard.
    pub fn failures(&self) -> u32 {
        lock(&self.inner).saved.failures
    }

    /// Real input in the window: the idle timer starts again. Background polling must not call this.
    pub fn activity(&self) {
        let mut inner = lock(&self.inner);
        self.expire(&mut inner);
        if !inner.locked {
            inner.active_at = self.now();
        }
    }

    /// A call from a paired computer (`local` false) that a person made keeps the app from idling
    /// shut. Like any activity it never unlocks, and it does not touch a lock from you or the guard.
    pub fn paired_activity(&self, command: &str, local: bool) {
        if !local && PAIRED_ACTIVITY.contains(&command) {
            self.activity();
        }
    }

    pub fn status(&self) -> Value {
        let mut inner = lock(&self.inner);
        self.expire(&mut inner);
        let now = self.now();
        let state = match (&inner.hash, inner.locked) {
            (Hash::Missing, _) => "setup",
            (Hash::Broken(_), _) => "broken",
            (Hash::Set(_), true) => "locked",
            (Hash::Set(_), false) => "unlocked",
        };
        let wait_ms = (inner.saved.wait_until - now).max(0);
        json!({
            "state": state,
            "reason": inner.reason,
            "failures": inner.saved.failures,
            "wait_s": (wait_ms + 999) / 1000,
            "idle_minutes": inner.saved.idle_minutes,
            "recovery": format!("close Phantom, then run: rm {}/auth.hash {}/auth.state", self.config.display(), self.config.display()),
        })
    }

    /// First run only: store the passphrase and unlock.
    pub fn set_passphrase(&self, passphrase: &str) -> Result<()> {
        let _one = lock(&self.attempt);
        if !matches!(lock(&self.inner).hash, Hash::Missing) {
            return Err("a passphrase is already set".into());
        }
        check_passphrase(passphrase)?;
        let salt = SaltString::generate(&mut OsRng);
        let hash = hasher().hash_password(passphrase.as_bytes(), &salt).map_err(|e| e.to_string())?.to_string();
        self.make_folder()?;
        // create_new: a file that appeared meanwhile (another copy of Phantom) is never overwritten.
        write_private(&self.config.join("auth.hash"), &hash, false)?;
        let mut inner = lock(&self.inner);
        inner.hash = Hash::Set(hash);
        inner.saved.failures = 0;
        inner.saved.wait_until = 0;
        self.save(&inner.saved);
        inner.locked = false;
        inner.active_at = self.now();
        inner.reason.clear();
        log_event(&self.data, "passphrase-set", "first run");
        Ok(())
    }

    /// Check `passphrase` against the hash, counting failures and enforcing the wait.
    fn verify(&self, passphrase: &str, what: &str) -> Result<()> {
        let hash = {
            let inner = lock(&self.inner);
            let wait_ms = inner.saved.wait_until - self.now();
            if wait_ms > 0 {
                return Err(format!("too many wrong attempts: wait {} s", (wait_ms + 999) / 1000).into());
            }
            match &inner.hash {
                Hash::Set(h) => h.clone(),
                Hash::Missing => return Err("set a passphrase first".into()),
                Hash::Broken(why) => return Err(format!("{why}; see the recovery steps").into()),
            }
        };
        // Slow on purpose; only `attempt` is held meanwhile.
        let ok = passphrase.len() <= MAX_PASSPHRASE
            && PasswordHash::new(&hash).is_ok_and(|h| hasher().verify_password(passphrase.as_bytes(), &h).is_ok());
        let mut inner = lock(&self.inner);
        if ok {
            if inner.saved.failures > 0 {
                log_event(&self.data, "attempts-before-success", &inner.saved.failures.to_string());
            }
            inner.saved.failures = 0;
            inner.saved.wait_until = 0;
            self.save(&inner.saved);
            return Ok(());
        }
        inner.saved.failures = inner.saved.failures.saturating_add(1);
        let wait = wait_after(inner.saved.failures);
        inner.saved.wait_until = self.now() + (wait as i64) * 1000;
        self.save(&inner.saved);
        log_event(&self.data, "failed", &format!("{what}: {} in a row, next wait {wait} s", inner.saved.failures));
        let failures = inner.saved.failures;
        // Release the state before the guard runs: its response may call `lock_now`.
        drop(inner);
        crate::guard::failed_unlock(failures);
        Err(if wait > 0 {
            format!("wrong passphrase: wait {wait} s before the next attempt")
        } else {
            "wrong passphrase".to_string()
        }
        .into())
    }

    pub fn unlock(&self, passphrase: &str) -> Result<()> {
        let _one = lock(&self.attempt);
        if !lock(&self.inner).locked {
            return Ok(());
        }
        self.verify(passphrase, "unlock")?;
        let mut inner = lock(&self.inner);
        inner.locked = false;
        inner.active_at = self.now();
        inner.reason.clear();
        log_event(&self.data, "unlock", "");
        Ok(())
    }

    /// While unlocked: replace the passphrase, after checking the current one.
    pub fn change_passphrase(&self, old: &str, new: &str) -> Result<()> {
        let _one = lock(&self.attempt);
        if self.is_locked() {
            return Err(LOCKED.into());
        }
        check_passphrase(new)?;
        self.verify(old, "change passphrase")?;
        let salt = SaltString::generate(&mut OsRng);
        let hash = hasher().hash_password(new.as_bytes(), &salt).map_err(|e| e.to_string())?.to_string();
        self.make_folder()?;
        write_private(&self.config.join("auth.hash"), &hash, true)?;
        lock(&self.inner).hash = Hash::Set(hash);
        log_event(&self.data, "passphrase-changed", "");
        Ok(())
    }

    pub fn set_idle_minutes(&self, minutes: u32) -> Result<()> {
        if !IDLE_RANGE.contains(&minutes) {
            return Err(format!("choose {} to {} minutes", IDLE_RANGE.start(), IDLE_RANGE.end()).into());
        }
        let mut inner = lock(&self.inner);
        self.expire(&mut inner);
        if inner.locked {
            return Err(LOCKED.into());
        }
        inner.saved.idle_minutes = minutes;
        self.save(&inner.saved);
        log_event(&self.data, "idle-minutes", &minutes.to_string());
        Ok(())
    }

    /// The hook in `Service::call`: answers the lock's own commands, refuses everything else while locked,
    /// and lets the rest through (`None`). `local` is false for a paired machine.
    pub fn gate(&self, command: &str, args: &Value, local: bool) -> Option<Result<Value>> {
        if !is_auth_command(command) {
            return self.is_locked().then(|| Err(LOCKED.into()));
        }
        if !local && !REMOTE_AUTH_COMMANDS.contains(&command) {
            return Some(Err("only the window of this computer can do that".into()));
        }
        let arg = |key: &str| args[key].as_str().ok_or_else(|| format!("missing `{key}`"));
        let done = |r: Result<()>| r.map(|()| self.status());
        Some(match command {
            "auth_status" => Ok(self.status()),
            "auth_activity" => {
                self.activity();
                Ok(Value::Null)
            }
            "lock" => {
                self.lock_now(if local { "locked on demand" } else { "locked from a paired machine" });
                Ok(self.status())
            }
            "unlock" => arg("passphrase").map_err(Into::into).and_then(|p| done(self.unlock(p))),
            "set_passphrase" => arg("passphrase").map_err(Into::into).and_then(|p| done(self.set_passphrase(p))),
            "change_passphrase" => match (arg("old"), arg("new")) {
                (Ok(old), Ok(new)) => done(self.change_passphrase(old, new)),
                (Err(e), _) | (_, Err(e)) => Err(e.into()),
            },
            "set_idle_minutes" => match args["minutes"].as_u64() {
                Some(m) => done(self.set_idle_minutes(u32::try_from(m).unwrap_or(u32::MAX))),
                None => Err("missing `minutes`".into()),
            },
            _ => Err("that action is not available".into()),
        })
    }

    /// Unlocked without a passphrase, for programs that drive the service in-process (tests, the
    /// evaluation example). They already run as the owner, so the lock has nothing to add there.
    pub(crate) fn unlock_in_process(&self) {
        let mut inner = lock(&self.inner);
        inner.locked = false;
        inner.idle_lock = false;
        inner.active_at = self.now();
    }
}

impl crate::Service {
    /// The app lock, for the guard and the desktop shell.
    pub fn auth(&self) -> Arc<Auth> {
        self.auth.clone()
    }

    /// Lock the app at once (the guard's automatic response). See [`Auth::lock_now`].
    pub fn lock_now(&self, reason: &str) {
        self.auth.lock_now(reason);
    }

    pub fn is_locked(&self) -> bool {
        self.auth.is_locked()
    }

    /// Stop the running tool or agent and the reply being written, as the `stop` command does. `stop` itself
    /// is refused while locked, so the guard calls this after [`Service::lock_now`].
    pub fn stop_running(&self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(flag) = self.reply_cancel.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// The service without the lock, for programs that drive it in-process instead of a window: tests and
    /// `examples/eval.rs`. The desktop app and remote access use [`Service::open`](crate::Service::open).
    pub fn open_unlocked(paths: deck_core::deck::Paths) -> Result<Self> {
        let service = Self::open(paths)?;
        service.auth.unlock_in_process();
        Ok(service)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct Fixture {
        root: PathBuf,
        clock: Arc<AtomicI64>,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("deck-auth-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            Self { root, clock: Arc::new(AtomicI64::new(1_000_000)) }
        }
        fn auth(&self) -> Auth {
            let clock = self.clock.clone();
            Auth::with_clock(self.root.join("config"), self.root.join("data"), Arc::new(move || clock.load(Ordering::SeqCst)))
        }
        fn advance(&self, ms: i64) {
            self.clock.fetch_add(ms, Ordering::SeqCst);
        }
        fn log(&self) -> String {
            fs::read_to_string(self.root.join("data/security.log")).unwrap_or_default()
        }
    }

    fn mode(p: &Path) -> u32 {
        fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn first_run_sets_a_private_hash_and_unlocks() {
        let f = Fixture::new("setup");
        let auth = f.auth();
        assert!(auth.is_locked(), "before a passphrase is set nothing may run");
        assert_eq!(auth.status()["state"], "setup");
        assert!(auth.set_passphrase("short").is_err());
        auth.set_passphrase("correct horse").unwrap();
        assert!(!auth.is_locked());
        let hash = f.root.join("config/auth.hash");
        assert_eq!(mode(&hash), 0o600);
        assert_eq!(mode(&f.root.join("config")), 0o700);
        let stored = fs::read_to_string(&hash).unwrap();
        assert!(stored.starts_with("$argon2id$"), "{stored}");
        assert!(!stored.contains("correct horse"));
        // Once set, it cannot be set again without the old one.
        assert!(auth.set_passphrase("another one").is_err());
        // A new start begins locked and knows the passphrase.
        let again = f.auth();
        assert_eq!(again.status()["state"], "locked");
        assert!(again.set_passphrase("attacker pass").is_err());
        again.unlock("correct horse").unwrap();
        assert!(!again.is_locked());
        assert_eq!(mode(&f.root.join("data/security.log")), 0o600);
        assert!(!f.log().contains("correct horse"), "the passphrase must never be logged");
    }

    #[test]
    fn wrong_passphrases_wait_longer_each_time_and_survive_a_restart() {
        assert_eq!((0..=5).map(wait_after).collect::<Vec<_>>(), [0, 0, 0, 2, 4, 8]);
        assert_eq!(wait_after(40), MAX_WAIT_S);
        let f = Fixture::new("backoff");
        f.auth().set_passphrase("correct horse").unwrap();
        let auth = f.auth();
        for _ in 0..2 {
            assert_eq!(auth.unlock("wrong").unwrap_err().to_string(), "wrong passphrase");
        }
        let e = auth.unlock("wrong").unwrap_err().to_string();
        assert!(e.contains("wait 2 s"), "{e}");
        // During the wait even the right passphrase is not checked.
        let e = auth.unlock("correct horse").unwrap_err().to_string();
        assert!(e.contains("too many wrong attempts"), "{e}");
        assert!(auth.is_locked());
        // A restart keeps the count and the wait.
        let auth = f.auth();
        assert_eq!(auth.failures(), 3);
        assert_eq!(auth.status()["wait_s"], 2);
        f.advance(2_000);
        assert!(auth.unlock("wrong").unwrap_err().to_string().contains("wait 4 s"));
        f.advance(4_000);
        auth.unlock("correct horse").unwrap();
        assert_eq!(auth.failures(), 0);
        assert_eq!(mode(&f.root.join("config/auth.state")), 0o600);
        let log = f.log();
        assert!(log.contains("failed unlock: 4 in a row"), "{log}");
        assert!(!log.contains("wrong"), "attempted passphrases must never be logged");
    }

    #[test]
    fn idle_time_locks_and_only_real_activity_counts() {
        let f = Fixture::new("idle");
        let auth = f.auth();
        auth.set_passphrase("correct horse").unwrap();
        f.advance(14 * 60_000);
        let _ = auth.status(); // polling is not activity
        auth.activity();
        f.advance(14 * 60_000);
        assert!(!auth.is_locked());
        f.advance(2 * 60_000);
        assert!(auth.is_locked());
        assert!(auth.status()["reason"].as_str().unwrap().contains("idle"));
        // Activity while locked does not unlock.
        auth.activity();
        assert!(auth.is_locked());
        auth.unlock("correct horse").unwrap();
        assert!(auth.set_idle_minutes(0).is_err());
        auth.set_idle_minutes(1).unwrap();
        f.advance(61_000);
        assert!(auth.is_locked());
        assert_eq!(f.auth().status()["idle_minutes"], 1, "the setting is kept");
    }

    #[test]
    fn a_damaged_hash_file_stays_locked() {
        let f = Fixture::new("broken");
        fs::create_dir_all(f.root.join("config")).unwrap();
        fs::write(f.root.join("config/auth.hash"), "nonsense").unwrap();
        let auth = f.auth();
        assert_eq!(auth.status()["state"], "broken");
        assert!(auth.set_passphrase("correct horse").is_err());
        assert!(auth.unlock("nonsense").is_err());
        assert!(auth.is_locked());
    }

    #[test]
    fn the_gate_refuses_while_locked_and_paired_machines_cannot_unlock() {
        let f = Fixture::new("gate");
        let auth = f.auth();
        assert!(auth.gate("workspace", &json!({}), true).unwrap().unwrap_err().to_string().starts_with("locked:"));
        assert!(auth.gate("set_passphrase", &json!({"passphrase": "correct horse"}), false).unwrap().is_err());
        let s = auth.gate("set_passphrase", &json!({"passphrase": "correct horse"}), true).unwrap().unwrap();
        assert_eq!(s["state"], "unlocked");
        assert!(auth.gate("workspace", &json!({}), true).is_none());
        assert_eq!(auth.gate("lock", &json!({}), false).unwrap().unwrap()["state"], "locked");
        assert!(auth.gate("unlock", &json!({"passphrase": "correct horse"}), false).unwrap().is_err());
        assert!(auth.is_locked());
        assert!(auth.gate("unlock", &json!({"passphrase": "correct horse"}), true).unwrap().is_ok());
        assert!(auth.gate("change_passphrase", &json!({"old": "nope", "new": "battery staple"}), true).unwrap().is_err());
        auth.gate("change_passphrase", &json!({"old": "correct horse", "new": "battery staple"}), true).unwrap().unwrap();
        auth.lock_now("on demand");
        auth.lock_now("guard: test rule");
        assert_eq!(auth.status()["reason"], "guard: test rule");
        assert!(f.log().contains("lock guard: test rule (already locked)"));
        assert!(auth.unlock("correct horse").is_err());
        auth.unlock("battery staple").unwrap();
        assert!(f.log().contains("lock guard: test rule"));
    }
}
