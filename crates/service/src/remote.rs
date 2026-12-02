//! Using CTFDeck on this machine from another one, over Tailscale.
//!
//! The host listens only on its Tailscale address, so traffic is encrypted and
//! only machines in your tailnet can reach it. Each request must also carry the
//! pairing code. A paired machine can approve commands, which run on the host.

use crate::{Emit, MAX_UPLOAD, Service};
use deck_core::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PORT: u16 = 8420;
const MAX_HEADERS: u64 = 8 * 1024;
const MAX_BODY: usize = MAX_UPLOAD / 3 * 4 + 1024 * 1024;
const MAX_CONNECTIONS: usize = 16;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Host {
    pub name: String,
    pub address: String,
    pub code: String,
}

/// What this machine remembers, in a file only its owner can read.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    /// Let other machines connect while the app is open.
    #[serde(default)]
    pub share: bool,
    #[serde(default)]
    pub code: String,
    /// Let connected machines open terminals on this one.
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub hosts: Vec<Host>,
}

impl Settings {
    pub fn load(folder: &Path) -> Self {
        std::fs::read_to_string(folder.join("remote.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) -> Result<()> {
        let temporary = folder.join("remote.json.new");
        let _ = std::fs::remove_file(&temporary);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?
            .write_all(serde_json::to_string_pretty(self)?.as_bytes())?;
        std::fs::rename(temporary, folder.join("remote.json"))?;
        Ok(())
    }
}

/// A random 80-bit pairing code, written as `xxxx-xxxx-xxxx-xxxx`.
pub fn new_code() -> Result<String> {
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789x";
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let letters: Vec<char> = bytes.iter().map(|&b| LETTERS[(b & 31) as usize] as char).collect();
    Ok(letters.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
}

/// Tailscale gives every machine an address in 100.64.0.0/10.
pub fn is_tailscale(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v) if v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]))
}

fn tailscale(args: &[&str]) -> Result<String> {
    let out = Command::new("timeout")
        .args(["10", "tailscale"])
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err("Tailscale is not running on this machine".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn own_address() -> Result<Ipv4Addr> {
    let ip: Ipv4Addr = tailscale(&["ip", "-4"])?.lines().next().unwrap_or("").trim().parse()?;
    if !is_tailscale(ip.into()) {
        return Err("Tailscale gave no usable address".into());
    }
    Ok(ip)
}

/// Machines in the tailnet that are switched on: `(name, address)`.
pub fn peers() -> Result<Vec<(String, String)>> {
    Ok(read_peers(&serde_json::from_str(&tailscale(&["status", "--json"])?)?))
}

fn read_peers(status: &Value) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = status["Peer"]
        .as_object()
        .into_iter()
        .flat_map(|peers| peers.values())
        .filter(|p| p["Online"] == true)
        .filter_map(|p| {
            let address = p["TailscaleIPs"].as_array()?.iter().find_map(|a| {
                let a = a.as_str()?;
                a.parse().ok().filter(|&ip| is_tailscale(ip)).map(|_| a.to_string())
            })?;
            Some((p["HostName"].as_str().unwrap_or("machine").to_string(), address))
        })
        .collect();
    found.sort();
    found
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// A running listener. Dropping it stops accepting connections.
pub struct Listener {
    stop: Arc<AtomicBool>,
    pub address: SocketAddr,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the thread that is waiting for a connection.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
    }
}

pub fn serve(service: Arc<Service>, address: SocketAddr, code: String) -> Result<Listener> {
    if code.len() < 16 {
        return Err("the pairing code is too short".into());
    }
    let listener = TcpListener::bind(address)?;
    let address = listener.local_addr()?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let open = Arc::new(AtomicUsize::new(0));
    // One wrong code at a time, and slowly, so the code cannot be guessed.
    let penalty = Arc::new(Mutex::new(()));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if stopped.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                open.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (service, code, open, penalty, stopped) =
                (service.clone(), code.clone(), open.clone(), penalty.clone(), stopped.clone());
            std::thread::spawn(move || {
                let _ = handle(&service, stream, &code, &penalty, &stopped);
                open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(Listener { stop, address })
}

fn handle(
    service: &Service,
    stream: TcpStream,
    code: &str,
    penalty: &Mutex<()>,
    stopped: &AtomicBool,
) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(Duration::from_secs(60)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut head = (&mut reader).take(MAX_HEADERS);
    let mut request = String::new();
    head.read_line(&mut request)?;
    let (mut length, mut authorised) = (0usize, false);
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Err("incomplete request".into());
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else { continue };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse()?;
        } else if name.eq_ignore_ascii_case("authorization") {
            authorised = value.trim().strip_prefix("Bearer ").is_some_and(|c| same(c, code));
        }
    }
    let mut stream = stream;
    let mut answer = |status: &str| {
        write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n")
    };
    // Nothing of the body is read until the caller has proved who it is.
    if !authorised {
        let _one = penalty.lock().unwrap_or_else(|e| e.into_inner());
        std::thread::sleep(Duration::from_secs(1));
        answer("401 Unauthorized")?;
        return Ok(());
    }
    if !request.starts_with("POST /rpc ") || length > MAX_BODY || stopped.load(Ordering::SeqCst) {
        answer("400 Bad Request")?;
        return Ok(());
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let call: Value = serde_json::from_slice(&body)?;
    answer("200 OK")?;
    let out = Mutex::new(stream);
    let send = |line: Value| {
        // A caller that went away does not stop the work.
        let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    };
    let result = service.call(
        call["command"].as_str().unwrap_or(""),
        &call["args"],
        false,
        &|event, payload| send(json!({"event": event, "payload": payload})),
    );
    send(match result {
        Ok(value) => json!({"result": value}),
        Err(e) => json!({"error": deck_core::runner::clean(&e.to_string())}),
    });
    Ok(())
}

/// Ask a host to carry out an action, passing its progress to `emit`.
pub fn call(address: &str, port: u16, code: &str, command: &str, args: &Value, emit: &Emit) -> Result<Value> {
    let ip: IpAddr = address.parse().map_err(|_| "that is not an address")?;
    // The traffic is only private inside Tailscale (or on this machine).
    if !is_tailscale(ip) && !ip.is_loopback() {
        return Err("only Tailscale addresses can be used".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(1900))
        .redirects(0)
        .build();
    let response = agent
        .post(&format!("http://{}/rpc", SocketAddr::new(ip, port)))
        .set("Authorization", &format!("Bearer {code}"))
        .set("Content-Type", "application/json")
        .send_string(&json!({"command": command, "args": args}).to_string());
    let response = match response {
        Ok(r) => r,
        Err(ureq::Error::Status(401, _)) => return Err("the host refused the pairing code".into()),
        Err(ureq::Error::Status(c, _)) => return Err(format!("the host answered {c}").into()),
        Err(_) => {
            return Err("cannot reach the host: is it on, with CTFDeck open and sharing?".into());
        }
    };
    for line in BufReader::new(response.into_reader()).lines() {
        let mut message: Value = serde_json::from_str(&line?)?;
        if let Some(event) = message["event"].as_str().map(str::to_string) {
            emit(&event, message["payload"].take());
        } else if let Some(error) = message["error"].as_str() {
            return Err(error.to_string().into());
        } else {
            return Ok(message["result"].take());
        }
    }
    Err("the connection to the host was lost; check there before repeating the action".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use deck_core::deck::Paths;

    #[test]
    fn a_paired_machine_works_and_others_are_refused() {
        let root = std::env::temp_dir().join(format!("deck-remote-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Arc::new(Service::open_unlocked(paths).unwrap());
        let auth = service.auth();
        let code = new_code().unwrap();
        assert_eq!(code.len(), 19);
        let listener = serve(service, "127.0.0.1:0".parse().unwrap(), code.clone()).unwrap();
        let port = listener.address.port();
        let run = |code: &str, command: &str, args: Value| {
            call("127.0.0.1", port, code, command, &args, &|_, _| {})
        };
        let state = run(&code, "workspace", json!({})).unwrap();
        let id = state["challenges"][0]["id"].as_str().unwrap().to_string();
        assert!(run("wrong-code-wrong-cod", "workspace", json!({})).unwrap_err().to_string().contains("refused"));
        // Paths on the host cannot be read from outside, nor can local-only actions.
        assert!(run(&code, "add_file", json!({"id": id, "path": "/etc/passwd"})).is_err());
        assert!(run(&code, "open_bench", json!({})).is_err());
        let data = base64::engine::general_purpose::STANDARD.encode("flag{sent_over}");
        let view = run(&code, "upload_file", json!({"id": id, "name": "../../x/.evil", "data": data})).unwrap();
        assert_eq!(view["artifacts"][0]["name"], "evil");
        assert!(view["artifacts"][0]["path"].as_str().unwrap().starts_with(root.to_str().unwrap()));
        assert_eq!(view["flags"][0]["value"], "flag{sent_over}");
        // A typed command runs in the challenge's folder, where the file is by name.
        let seen = std::sync::Mutex::new(String::new());
        let view = call("127.0.0.1", port, &code, "run", &json!({"id": id, "line": "cat evil"}), &|event, p| {
            if event == "output" {
                seen.lock().unwrap().push_str(p["text"].as_str().unwrap_or(""));
            }
        })
        .unwrap();
        assert_eq!(*seen.lock().unwrap(), "flag{sent_over}");
        // With no target, `cat` runs offline and the label says so.
        assert!(view["executionHistory"][0]["label"].as_str().unwrap().ends_with("cat evil"));
        assert!(run(&code, "run", json!({"id": id, "line": "sudo id"})).is_err());
        assert!(run(&code, "term_open", json!({"id": id})).unwrap_err().to_string().contains("not allowed"));
        // An isolated run sees the challenge folder and nothing else of yours.
        std::fs::write(root.join("private.txt"), "secret").unwrap();
        let chal: i64 = id.parse().unwrap();
        let folder = root.join(format!("d/work/{chal}"));
        let wrapped = deck_core::sandbox::command(&folder, "sh", &["-c".into(),
            format!("cat evil; cat {}/private.txt 2>/dev/null || echo hidden", root.display())]);
        let out = std::process::Command::new("bwrap").args(&wrapped).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "flag{sent_over}hidden\n");
        assert!(call("8.8.8.8", port, &code, "workspace", &json!({}), &|_, _| {}).is_err());
        // While this computer is locked a paired machine is refused, and it cannot unlock it.
        auth.lock_now("test");
        assert!(run(&code, "workspace", json!({})).unwrap_err().to_string().contains("locked"));
        assert!(run(&code, "unlock", json!({"passphrase": "anything at all"})).unwrap_err().to_string().contains("only the window"));
        assert_eq!(run(&code, "auth_status", json!({})).unwrap()["state"], "setup");
        drop(listener);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_online_peers_and_saves_settings_privately() {
        let status = json!({"Peer": {
            "a": {"HostName": "pc", "Online": true, "TailscaleIPs": ["fd7a::1", "100.87.1.2"]},
            "b": {"HostName": "off", "Online": false, "TailscaleIPs": ["100.64.0.1"]}}});
        assert_eq!(read_peers(&status), [("pc".to_string(), "100.87.1.2".to_string())]);
        assert!(!is_tailscale("192.168.1.2".parse().unwrap()));
        let dir = std::env::temp_dir().join(format!("deck-set-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Settings { share: true, code: "c".into(), terminal: false, hosts: vec![] };
        s.save(&dir).unwrap();
        assert!(Settings::load(&dir).share);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join("remote.json")).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
