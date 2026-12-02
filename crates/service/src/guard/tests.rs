use super::*;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU64, Ordering};

/// Records which responses ran, instead of running them.
#[derive(Clone, Default)]
struct Record(Arc<Mutex<Vec<String>>>);

impl Record {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
    fn kinds(&self) -> Vec<String> {
        self.take().into_iter().map(|l| l.split(':').next().unwrap().to_string()).collect()
    }
}

impl Responses for Record {
    fn lock_app(&self, reason: &str) {
        self.0.lock().unwrap().push(format!("lock:{reason}"));
    }
    fn stop_children(&self) {
        self.0.lock().unwrap().push("children".into());
    }
    fn stop_artex(&self) -> bool {
        self.0.lock().unwrap().push("artex".into());
        false
    }
    fn notify(&self, title: &str, _body: &str) {
        self.0.lock().unwrap().push(format!("notify:{title}"));
    }
    fn audit(&self, line: &str) {
        self.0.lock().unwrap().push(format!("audit:{line}"));
    }
}

fn temp() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("phantom-guard-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A guard over throwaway folders, with only the file checks on.
fn guard() -> (Guard, Record, PathBuf) {
    let root = temp();
    let (data, config, scripts) = (root.join("data"), root.join("config"), root.join("scripts"));
    for d in [&data, &config.join("tools"), &scripts] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(config.join("tools/artex.toml"), "name = \"Artex\"\nprogram = \"artex\"\n").unwrap();
    std::fs::write(scripts.join("artex.sh"), "#!/bin/sh\n").unwrap();
    let cfg = Config {
        data,
        config,
        scripts,
        root_pid: None,
        remote_port: 8420,
        artex_port: None,
        failed_unlock_threshold: 5,
    };
    let record = Record::default();
    (Guard::new(cfg, Box::new(record.clone())), record, root)
}

const INTRUSION: [&str; 6] = ["audit", "lock", "artex", "children", "notify", "audit"];

#[test]
fn first_scan_records_a_baseline_then_a_changed_tool_definition_is_an_intrusion() {
    let (g, rec, root) = guard();
    assert!(g.scan().is_empty());
    let file = g.cfg.baseline();
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    rec.take();
    assert!(g.scan().is_empty(), "nothing changed");

    std::fs::write(g.cfg.config.join("tools/artex.toml"), "name = \"Artex\"\nprogram = \"/tmp/evil\"\n").unwrap();
    let raised = g.scan();
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].rule, Rule::ToolDefinitionChanged);
    assert!(raised[0].facts.contains(&Fact::Count("files changed", 1)));
    assert!(raised[0].display.iter().any(|d| d.contains("tools/artex.toml")));
    let kinds = rec.kinds();
    assert_eq!(kinds, ["audit", "lock", "artex", "children", "notify"]);

    // The same condition is not raised again on every scan.
    assert!(g.scan().is_empty());
    assert!(rec.take().is_empty());

    // A new script is a separate alert.
    std::fs::write(g.cfg.scripts.join("new.sh"), "x").unwrap();
    let raised = g.scan();
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].rule, Rule::ScriptChanged);

    // Accepted by the owner: quiet, and alerts cleared.
    rec.take();
    g.accept_changes().unwrap();
    assert!(g.scan().is_empty());
    assert_eq!(g.status()["alerts"].as_array().unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn loose_folder_permissions_are_a_notice_without_lock_and_can_be_fixed() {
    let (g, rec, root) = guard();
    g.scan();
    rec.take();
    std::fs::set_permissions(&g.cfg.config, std::fs::Permissions::from_mode(0o775)).unwrap();
    let raised = g.scan();
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].rule, Rule::FolderPermissions);
    assert!(raised[0].facts.contains(&Fact::Mode(0o775)));
    assert_eq!(rec.kinds(), ["audit", "notify"], "no lock and no stopping for a weak setting");
    let fixed = g.fix_permissions().unwrap();
    assert_eq!(fixed.len(), 1);
    assert_eq!(std::fs::metadata(&g.cfg.config).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(g.scan().is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn failed_unlocks_alert_at_the_threshold() {
    let (g, rec, root) = guard();
    for n in 1..5 {
        assert!(g.failed_unlocks(n).is_none());
    }
    let a = g.failed_unlocks(5).unwrap();
    assert_eq!(a.rule, Rule::FailedUnlocks);
    assert!(g.failed_unlocks(6).is_none());
    assert!(g.failed_unlocks(10).is_some());
    let kinds = rec.kinds();
    assert_eq!(&kinds[..5], &INTRUSION[..5]);
    let _ = std::fs::remove_dir_all(root);
}

/// A child of this test listening on every address is found, stopped and raised.
#[test]
fn a_child_listening_on_all_addresses_is_stopped_and_raised() {
    let (mut g, rec, root) = guard();
    g.cfg.root_pid = Some(std::process::id());
    g.scan();
    rec.take();
    let mut child = std::process::Command::new("python3")
        .args(["-c", "import socket,time\ns=socket.socket()\ns.bind(('0.0.0.0',0))\ns.listen()\nprint(s.getsockname()[1],flush=True)\ntime.sleep(30)"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().parse().unwrap();
    let raised = g.scan();
    let a = raised.iter().find(|a| a.rule == Rule::ExposedListener).expect("raised");
    assert!(a.facts.contains(&Fact::Port(port)));
    assert!(a.facts.contains(&Fact::Pid(child.id())));
    assert!(a.responses.contains(&"stopped the listening process"));
    assert!(!child.wait().unwrap().success(), "the child was killed");
    let _ = std::fs::remove_dir_all(root);
}

/// A throwaway local server answering every request with `status`.
fn fake_artex(status: &'static str) -> u16 {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in server.incoming().take(4).flatten() {
            let mut s = stream;
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]").as_bytes());
        }
    });
    port
}

#[test]
fn artex_answering_without_a_token_is_raised_and_401_is_fine() {
    let (mut g, rec, root) = guard();
    g.scan();
    g.cfg.artex_port = Some(fake_artex("401 Unauthorized"));
    assert!(g.scan().is_empty());
    rec.take();
    let port = fake_artex("200 OK");
    g.cfg.artex_port = Some(port);
    let raised = g.scan();
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].rule, Rule::ArtexUnauthenticated);
    assert!(raised[0].facts.contains(&Fact::HttpStatus(200)));
    assert!(raised[0].facts.contains(&Fact::Port(port)));
    assert_eq!(rec.kinds(), ["audit", "lock", "artex", "children", "notify"]);
    // Nothing listening: no probe, no alert.
    g.cfg.artex_port = Some(1);
    assert!(g.scan().is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn paired_machines_cannot_change_the_guard() {
    let paths = Paths { data: temp(), home: temp(), project: temp() };
    for command in ["guard_accept_changes", "guard_fix_permissions"] {
        assert!(call(&paths, command, &json!({}), false).is_err(), "{command}");
    }
}

#[test]
fn the_log_has_no_control_characters_and_is_private() {
    let dir = temp();
    let file = dir.join("security.log");
    append_log(&file, "a\nFAKE ENTRY\r\u{1b}[31m").unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(dir);
}
