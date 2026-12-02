//! Guard: intrusion detection with deterministic responses only.
//!
//! Checks: repeated failed unlocks, tampered tool definitions or helper scripts,
//! loose permissions on Phantom's folders, a Phantom child listening on a
//! non-loopback address, and ARTEX's web API answering without a token.
//!
//! On an intrusion the responses are fixed and never involve a model or ARTEX:
//! write the security log, lock the app, stop ARTEX if Phantom started it, stop
//! Phantom's own child processes, show a desktop notification. A notice (loose
//! folder permissions, a Phantom child listening on the network) is only logged,
//! notified and shown: an exposed listener is usually the owner's own reverse-shell
//! catcher (`nc -lvnp 4444`), so it is never stopped and never locks the app.
//! ARTEX is only ever started by a click (see `artex`), never by a detection,
//! because an attacker can cause detections on purpose.

pub mod artex;
mod tamper;

use deck_core::deck::Paths;
use deck_core::{Result, listeners, process};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// What was detected. The name is the only text of an alert that may reach ARTEX.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    FailedUnlocks,
    ToolDefinitionChanged,
    ScriptChanged,
    FolderPermissions,
    ExposedListener,
    ArtexUnauthenticated,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::FailedUnlocks => "failed-unlocks",
            Rule::ToolDefinitionChanged => "tool-definition-changed",
            Rule::ScriptChanged => "helper-script-changed",
            Rule::FolderPermissions => "folder-permissions",
            Rule::ExposedListener => "exposed-listener",
            Rule::ArtexUnauthenticated => "artex-api-without-auth",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Rule::FailedUnlocks => "Repeated wrong passphrases",
            Rule::ToolDefinitionChanged => "Tool definitions changed",
            Rule::ScriptChanged => "Helper scripts changed",
            Rule::FolderPermissions => "Phantom's folders are open to others",
            Rule::ExposedListener => "A Phantom process is listening on the network",
            Rule::ArtexUnauthenticated => "ARTEX answered without a login",
        }
    }

    /// An intrusion gets every response (lock, stop). A notice is only logged,
    /// notified and shown: a weak setting, or a listener (often the owner's own
    /// reverse-shell catcher, so it is never stopped).
    pub fn intrusion(self) -> bool {
        !matches!(self, Rule::FolderPermissions | Rule::ExposedListener)
    }
}

/// A fact Phantom produced itself. There is deliberately no text variant: this
/// type is what keeps attacker-supplied strings out of ARTEX's brief.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Count(&'static str, u64),
    Port(u16),
    Pid(u32),
    Sha256(tamper::Hash),
    Mode(u32),
    Uid(u32),
    HttpStatus(u16),
}

impl Fact {
    pub fn line(&self) -> String {
        match self {
            Fact::Count(what, n) => format!("{what}: {n}"),
            Fact::Port(p) => format!("port: {p}"),
            Fact::Pid(p) => format!("process id: {p}"),
            Fact::Sha256(h) => format!("sha256: {}", tamper::hex(h)),
            Fact::Mode(m) => format!("mode: {m:04o}"),
            Fact::Uid(u) => format!("owner uid: {u}"),
            Fact::HttpStatus(s) => format!("http status: {s}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub id: u64,
    pub rule: Rule,
    pub at_ms: i64,
    pub facts: Vec<Fact>,
    /// For the screen only (file names, paths). Never written into a brief.
    pub display: Vec<String>,
    pub responses: Vec<&'static str>,
    pub dismissed: bool,
}

impl Alert {
    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "rule": self.rule.name(),
            "title": self.rule.title(),
            "intrusion": self.rule.intrusion(),
            "at": self.at_ms,
            "facts": self.facts.iter().map(Fact::line).collect::<Vec<_>>(),
            "display": self.display,
            "responses": self.responses,
        })
    }
}

/// The automatic responses. Deterministic only; nothing here starts anything.
pub trait Responses: Send + Sync {
    fn lock_app(&self, reason: &str);
    fn stop_children(&self);
    /// Stops ARTEX only if Phantom started it; returns whether it did.
    fn stop_artex(&self) -> bool;
    /// `urgent` for an intrusion; a notice uses normal urgency, so it does not stay on screen.
    fn notify(&self, title: &str, body: &str, urgent: bool);
    fn audit(&self, line: &str);
}

/// The real responses.
pub struct SystemResponses {
    pub log: PathBuf,
}

impl Responses for SystemResponses {
    fn lock_app(&self, reason: &str) {
        if let Some(auth) = AUTH.get() {
            auth.lock_now(reason);
        }
    }

    fn stop_children(&self) {
        process::kill_all();
    }

    fn stop_artex(&self) -> bool {
        artex::stop()
    }

    fn notify(&self, title: &str, body: &str, urgent: bool) {
        // Fixed texts only (rule titles), never file names or other outside strings.
        let urgency = if urgent { "--urgency=critical" } else { "--urgency=normal" };
        if let Ok(mut child) = std::process::Command::new("notify-send")
            .args(["--app-name=Phantom", urgency, "--", title, body])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            std::thread::spawn(move || child.wait());
        }
    }

    fn audit(&self, line: &str) {
        let _ = append_log(&self.log, line);
    }
}

/// One line in the security log (0600; shared with the app lock's entries).
pub fn append_log(file: &Path, line: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(file)?;
    let clean: String = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    writeln!(f, "{} guard {clean}", deck_core::store::now())
}

pub struct Config {
    pub data: PathBuf,
    /// `~/.config/ctfdeck`; tool definitions are in `tools/` below it.
    pub config: PathBuf,
    pub scripts: PathBuf,
    /// Audit listeners of this process tree; `None` skips the check.
    pub root_pid: Option<u32>,
    /// Phantom's own remote-access port, expected on the root process.
    pub remote_port: u16,
    /// Probe ARTEX's API on this loopback port; `None` skips the check.
    pub artex_port: Option<u16>,
    pub failed_unlock_threshold: u32,
}

impl Config {
    pub fn system(paths: &Paths) -> Self {
        Self {
            data: paths.data.clone(),
            config: paths.home.join(".config/ctfdeck"),
            scripts: paths.project.join("scripts"),
            root_pid: Some(std::process::id()),
            remote_port: crate::remote::PORT,
            artex_port: Some(artex::PORT),
            failed_unlock_threshold: 5,
        }
    }

    fn baseline(&self) -> PathBuf {
        self.data.join("guard/baseline.json")
    }

    fn settings(&self) -> PathBuf {
        self.data.join("guard/settings.json")
    }

    /// Ports a child may listen on without even an alert (e.g. a reverse-shell
    /// catcher): `{"allow_ports": [4444]}` in `guard/settings.json`.
    fn allowed_ports(&self) -> Vec<u16> {
        std::fs::read_to_string(self.settings())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["allow_ports"].as_array().map(|a| a.iter().filter_map(|p| p.as_u64()).map(|p| p as u16).collect()))
            .unwrap_or_default()
    }
}

struct Finding {
    rule: Rule,
    /// Same key on the next scan: same condition, not raised again.
    key: String,
    facts: Vec<Fact>,
    display: Vec<String>,
}

#[derive(Default)]
struct State {
    alerts: Vec<Alert>,
    next_id: u64,
    active: HashSet<String>,
}

pub struct Guard {
    pub cfg: Config,
    responses: Box<dyn Responses>,
    state: Mutex<State>,
}

fn uid() -> u32 {
    // SAFETY: getuid cannot fail and touches no memory.
    unsafe { libc::getuid() }
}

impl Guard {
    pub fn new(cfg: Config, responses: Box<dyn Responses>) -> Self {
        Self { cfg, responses, state: Mutex::default() }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tamper(&self, out: &mut Vec<Finding>) {
        let now = tamper::snapshot(&self.cfg.config.join("tools"), &self.cfg.scripts);
        let Some(old) = tamper::load(&self.cfg.baseline()) else {
            // First run: what is there now is the reference.
            let _ = tamper::save(&self.cfg.baseline(), &tamper::to_baseline(deck_core::store::now(), &now));
            self.responses.audit("tamper baseline recorded");
            return;
        };
        let d = tamper::diff(&old, &now);
        for (rule, prefix) in [(Rule::ToolDefinitionChanged, "tools/"), (Rule::ScriptChanged, "scripts/")] {
            let added: Vec<_> = d.added.iter().filter(|(n, _)| n.starts_with(prefix)).collect();
            let changed: Vec<_> = d.changed.iter().filter(|(n, _)| n.starts_with(prefix)).collect();
            let removed: Vec<_> = d.removed.iter().filter(|n| n.starts_with(prefix)).collect();
            if added.is_empty() && changed.is_empty() && removed.is_empty() {
                continue;
            }
            let mut facts = vec![
                Fact::Count("files added", added.len() as u64),
                Fact::Count("files changed", changed.len() as u64),
                Fact::Count("files removed", removed.len() as u64),
            ];
            let hashes: Vec<_> = added.iter().chain(&changed).map(|(_, h)| *h).collect();
            facts.extend(hashes.iter().take(8).map(|h| Fact::Sha256(*h)));
            let mut display: Vec<String> = added.iter().map(|(n, _)| format!("added {n}")).collect();
            display.extend(changed.iter().map(|(n, _)| format!("changed {n}")));
            display.extend(removed.iter().map(|n| format!("removed {n}")));
            let key = format!("{}:{}", rule.name(), display.join("|") + &hashes.iter().map(tamper::hex).collect::<String>());
            out.push(Finding { rule, key, facts, display });
        }
    }

    fn permissions(&self, out: &mut Vec<Finding>) {
        let me = uid();
        for dir in [self.cfg.config.clone(), self.cfg.config.join("tools"), self.cfg.data.clone()] {
            let Ok(meta) = std::fs::symlink_metadata(&dir) else { continue };
            let mode = meta.mode() & 0o7777;
            if meta.uid() != me || mode & 0o077 != 0 || meta.file_type().is_symlink() {
                out.push(Finding {
                    rule: Rule::FolderPermissions,
                    key: format!("perm:{}:{mode}:{}", dir.display(), meta.uid()),
                    facts: vec![Fact::Mode(mode), Fact::Uid(meta.uid())],
                    display: vec![format!("{} (mode {mode:04o}; should be 0700, owned by you)", dir.display())],
                });
            }
        }
    }

    fn listeners(&self, out: &mut Vec<Finding>) {
        let Some(root) = self.cfg.root_pid else { return };
        let allowed = self.cfg.allowed_ports();
        let remote = self.cfg.remote_port;
        let expected = |l: &listeners::Listener| (l.pid == root && l.port == remote) || allowed.contains(&l.port);
        for l in listeners::unexpected(root, &expected) {
            out.push(Finding {
                rule: Rule::ExposedListener,
                key: format!("listener:{}:{}", l.pid, l.port),
                facts: vec![Fact::Pid(l.pid), Fact::Port(l.port)],
                display: vec![
                    format!("process {} listens on {}:{} (left running)", l.pid, l.addr, l.port),
                    format!("expected? add {} to allow_ports in {}", l.port, self.cfg.settings().display()),
                ],
            });
        }
    }

    fn artex_api(&self, out: &mut Vec<Finding>) {
        let Some(port) = self.cfg.artex_port else { return };
        if !listeners::loopback_port_open(port) {
            return;
        }
        if let Some(status) = probe_unauthenticated(port)
            && (200..300).contains(&status)
        {
            out.push(Finding {
                rule: Rule::ArtexUnauthenticated,
                key: format!("artex:{port}:{status}"),
                facts: vec![Fact::Port(port), Fact::HttpStatus(status)],
                display: vec![format!("GET /api/tasks on 127.0.0.1:{port} without a token answered {status}")],
            });
        }
    }

    /// Run every check now. Returns the alerts raised by this scan.
    pub fn scan(&self) -> Vec<Alert> {
        let mut found = Vec::new();
        self.tamper(&mut found);
        self.permissions(&mut found);
        self.listeners(&mut found);
        self.artex_api(&mut found);
        let keys: HashSet<String> = found.iter().map(|f| f.key.clone()).collect();
        let fresh: Vec<Finding> = {
            let mut state = self.state();
            let fresh = found.into_iter().filter(|f| !state.active.contains(&f.key)).collect();
            // A condition that went away and comes back is raised again.
            state.active = keys;
            fresh
        };
        fresh.into_iter().map(|f| self.raise(f)).collect()
    }

    /// Called by the app lock after each wrong passphrase with the number of
    /// failures in a row. Raises an alert at the threshold and each multiple of it.
    pub fn failed_unlocks(&self, consecutive: u32) -> Option<Alert> {
        let t = self.cfg.failed_unlock_threshold.max(1);
        if consecutive < t || consecutive % t != 0 {
            return None;
        }
        Some(self.raise(Finding {
            rule: Rule::FailedUnlocks,
            key: String::new(),
            facts: vec![Fact::Count("wrong passphrases in a row", consecutive as u64)],
            display: Vec::new(),
        }))
    }

    fn raise(&self, f: Finding) -> Alert {
        let r = &self.responses;
        let mut done = Vec::new();
        let facts: Vec<String> = f.facts.iter().map(Fact::line).collect();
        r.audit(&format!("ALERT {} {}", f.rule.name(), facts.join(", ")));
        done.push("written to the security log");
        if f.rule.intrusion() {
            r.lock_app(f.rule.name());
            done.push("locked Phantom");
            if r.stop_artex() {
                done.push("stopped ARTEX");
            }
            r.stop_children();
            done.push("stopped Phantom's running tools");
        }
        r.notify(&format!("Phantom: {}", f.rule.title()), "Open Phantom to see the alert.", f.rule.intrusion());
        done.push("desktop notification");
        let mut state = self.state();
        state.next_id += 1;
        let alert = Alert {
            id: state.next_id,
            rule: f.rule,
            at_ms: deck_core::store::now(),
            facts: f.facts,
            display: f.display,
            responses: done,
            dismissed: false,
        };
        state.alerts.push(alert.clone());
        // Keep memory bounded; the log has everything.
        if state.alerts.len() > 200 {
            state.alerts.remove(0);
        }
        alert
    }

    pub fn alert(&self, id: u64) -> Option<Alert> {
        self.state().alerts.iter().find(|a| a.id == id).cloned()
    }

    pub fn dismiss(&self, id: u64) {
        if let Some(a) = self.state().alerts.iter_mut().find(|a| a.id == id) {
            a.dismissed = true;
        }
    }

    /// The owner says the changed files are theirs: record them as the new reference.
    pub fn accept_changes(&self) -> Result<()> {
        let now = tamper::snapshot(&self.cfg.config.join("tools"), &self.cfg.scripts);
        tamper::save(&self.cfg.baseline(), &tamper::to_baseline(deck_core::store::now(), &now))?;
        self.responses.audit("tamper baseline accepted by the owner");
        let mut state = self.state();
        state.active.retain(|k| !k.starts_with(Rule::ToolDefinitionChanged.name()) && !k.starts_with(Rule::ScriptChanged.name()));
        for a in state.alerts.iter_mut() {
            if matches!(a.rule, Rule::ToolDefinitionChanged | Rule::ScriptChanged) {
                a.dismissed = true;
            }
        }
        Ok(())
    }

    /// Set Phantom's folders to 0700. Only folders the owner owns; never follows links.
    pub fn fix_permissions(&self) -> Result<Vec<String>> {
        let me = uid();
        let mut fixed = Vec::new();
        for dir in [self.cfg.config.clone(), self.cfg.config.join("tools"), self.cfg.data.clone()] {
            let Ok(meta) = std::fs::symlink_metadata(&dir) else { continue };
            if !meta.is_dir() || meta.uid() != me || meta.mode() & 0o077 == 0 {
                continue;
            }
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
            fixed.push(dir.display().to_string());
        }
        self.responses.audit(&format!("folder permissions set to 0700: {} folders", fixed.len()));
        let mut state = self.state();
        state.active.retain(|k| !k.starts_with("perm:"));
        for a in state.alerts.iter_mut().filter(|a| a.rule == Rule::FolderPermissions) {
            a.dismissed = true;
        }
        Ok(fixed)
    }

    pub fn status(&self) -> Value {
        let state = self.state();
        let alerts: Vec<Value> = state.alerts.iter().filter(|a| !a.dismissed).map(Alert::json).collect();
        let baseline = tamper::load(&self.cfg.baseline()).map(|b| b.recorded_ms);
        json!({
            "alerts": alerts,
            "baselineAt": baseline,
            "artex": artex::status(),
        })
    }
}

/// `GET /api/tasks` on ARTEX without a token; the HTTP status, if it answered.
fn probe_unauthenticated(port: u16) -> Option<u16> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).redirects(0).build();
    match agent.get(&format!("http://127.0.0.1:{port}/api/tasks")).call() {
        Ok(r) => Some(r.status()),
        Err(ureq::Error::Status(code, _)) => Some(code),
        Err(_) => None,
    }
}

static GUARD: OnceLock<Arc<Guard>> = OnceLock::new();
static AUTH: OnceLock<Arc<crate::auth::Auth>> = OnceLock::new();

/// Give the guard the app lock, so a detection can lock the app. Call before `start`.
pub fn set_auth(auth: Arc<crate::auth::Auth>) {
    let _ = AUTH.set(auth);
}

/// The app's guard, made on first use.
pub fn install(paths: &Paths) -> Arc<Guard> {
    GUARD
        .get_or_init(|| {
            let cfg = Config::system(paths);
            let log = cfg.data.join("security.log");
            Arc::new(Guard::new(cfg, Box::new(SystemResponses { log })))
        })
        .clone()
}

/// Start watching: a scan shortly after start, then every minute.
pub fn start(paths: &Paths) {
    static STARTED: OnceLock<()> = OnceLock::new();
    let guard = install(paths);
    STARTED.get_or_init(|| {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            loop {
                guard.scan();
                std::thread::sleep(Duration::from_secs(60));
            }
        });
    });
}

/// For the app lock: report the number of wrong passphrases in a row.
/// Called by `auth` after each wrong passphrase, with its own state lock released.
pub fn failed_unlock(consecutive: u32) {
    if let Some(g) = GUARD.get() {
        g.failed_unlocks(consecutive);
    }
}

fn id_arg(args: &Value) -> Result<u64> {
    args["alert"].as_u64().ok_or_else(|| "missing `alert`".into())
}

/// The guard's commands. Anything that changes state or starts something is
/// only for this machine's own window (`local`), never a paired machine.
pub fn call(paths: &Paths, command: &str, args: &Value, local: bool) -> Result<Value> {
    let guard = install(paths);
    let local_only = || -> Result<()> {
        if local { Ok(()) } else { Err("only on the computer itself".into()) }
    };
    match command {
        "guard_status" => Ok(guard.status()),
        "guard_scan" => {
            guard.scan();
            Ok(guard.status())
        }
        "guard_dismiss" => {
            local_only()?;
            guard.dismiss(id_arg(args)?);
            Ok(guard.status())
        }
        "guard_accept_changes" => {
            local_only()?;
            guard.accept_changes()?;
            Ok(guard.status())
        }
        "guard_fix_permissions" => {
            local_only()?;
            guard.fix_permissions()?;
            Ok(guard.status())
        }
        "artex_brief" => {
            let alert = alert_arg(&guard, args)?;
            Ok(json!({"brief": artex::brief(alert.as_ref()), "warning": artex::WARNING}))
        }
        "artex_start" => {
            local_only()?;
            if !artex::artex_binary(paths).is_file() {
                return Err("ARTEX is not built (third_party/artex-global/artex)".into());
            }
            artex::start(paths, &paths.project.join("scripts/artex.sh"), true)
        }
        "artex_submit" => {
            local_only()?;
            let alert = alert_arg(&guard, args)?;
            artex::submit(artex::PORT, args["password"].as_str().ok_or("missing `password`")?, alert.as_ref())
        }
        "artex_stop" => {
            local_only()?;
            Ok(json!({"stopped": artex::stop()}))
        }
        _ => Err("that action is not available".into()),
    }
}

/// The alert named by `alert`, or `None` for a self-test.
fn alert_arg(guard: &Guard, args: &Value) -> Result<Option<Alert>> {
    match args["alert"].as_u64() {
        None => Ok(None),
        Some(id) => guard.alert(id).map(Some).ok_or_else(|| "that alert is gone".into()),
    }
}

#[cfg(test)]
mod tests;
