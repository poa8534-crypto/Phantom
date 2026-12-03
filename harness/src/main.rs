//! Phantom Harness: type here, the paired computer does everything else.
//!
//! No model or database is on this machine. The one thing it does here is look at and use this
//! Mac when you say so, within the rules of `crates/desktopctl`. It speaks the protocol of
//! `crates/service/src/remote.rs`: a `POST /rpc` over Tailscale carrying the
//! pairing code, answered by one JSON object per line.

// No black console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const PORT: u16 = 8420;

/// Everything this window may ask the other computer to do. Typed commands and files are left out on purpose.
const ALLOWED: [&str; 7] = ["workspace", "create_challenge", "ask", "decide", "verify_target", "stop", "cancel_reply"];

/// A Tailscale address (100.64.0.0/10), or this machine with a port for testing.
fn address(text: &str) -> Result<SocketAddr, String> {
    let text = text.trim();
    let (ip, port) = match text.parse::<SocketAddr>() {
        Ok(a) if a.ip().is_loopback() => (a.ip(), a.port()),
        _ => (text.parse::<IpAddr>().map_err(|_| "type the Tailscale address, like 100.x.y.z")?, PORT),
    };
    let tailscale = matches!(ip, IpAddr::V4(v) if v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]));
    // The traffic is only private inside Tailscale (or on this machine).
    if !tailscale && ip != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        return Err("only Tailscale addresses can be used".into());
    }
    Ok(SocketAddr::new(ip, port))
}

fn rpc(host: SocketAddr, code: &str, command: &str, args: &Value, event: &dyn Fn(&str, Value)) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(1900))
        .redirects(0)
        .build();
    let response = agent
        .post(&format!("http://{host}/rpc"))
        .set("Authorization", &format!("Bearer {code}"))
        .set("Content-Type", "application/json")
        .send_string(&json!({"command": command, "args": args}).to_string());
    let response = match response {
        Ok(r) => r,
        Err(ureq::Error::Status(401, _)) => return Err("the other computer refused the pairing code".into()),
        Err(ureq::Error::Status(c, _)) => return Err(format!("the other computer answered {c}")),
        Err(_) => return Err("cannot reach it: is it on, with Phantom open and sharing, and Tailscale running here?".into()),
    };
    for line in BufReader::new(response.into_reader()).lines() {
        let line = line.map_err(|e| e.to_string())?;
        let mut message: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(name) = message["event"].as_str().map(str::to_string) {
            event(&name, message["payload"].take());
        } else if let Some(error) = message["error"].as_str() {
            return Err(error.to_string());
        } else {
            return Ok(message["result"].take());
        }
    }
    Err("the connection was lost; check on the other computer before repeating the action".into())
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("host.json"))
}

fn saved(app: &AppHandle) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file(app).ok()?).ok()?).ok()?;
    Some((v["address"].as_str()?.to_string(), v["code"].as_str()?.to_string()))
}

/// The paired computer's address, never the code.
#[tauri::command]
fn paired(app: AppHandle) -> Option<String> {
    saved(&app).map(|(address, _)| address)
}

/// Try the address and code, and remember them only if they work.
#[tauri::command(async)]
fn pair(app: AppHandle, host: String, code: String) -> Result<(), String> {
    let code = code.trim();
    rpc(address(&host)?, code, "workspace", &json!({}), &|_, _| {})?;
    let path = file(&app)?;
    std::fs::create_dir_all(path.parent().ok_or("no settings folder")?).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    // Only its owner can read the file with the code. On Windows the user's own AppData folder,
    // where this is, is already closed to other users.
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&path)
        .and_then(|mut f| f.write_all(json!({"address": host.trim(), "code": code}).to_string().as_bytes()))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn forget(app: AppHandle) -> Result<(), String> {
    std::fs::remove_file(file(&app)?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn call(app: AppHandle, command: String, args: Value) -> Result<Value, String> {
    if !ALLOWED.contains(&command.as_str()) {
        return Err("that action is not available here".into());
    }
    let (host, code) = saved(&app).ok_or("not paired yet")?;
    rpc(address(&host)?, &code, &command, &args, &|name, payload| {
        // Only the two kinds of progress the window shows.
        if matches!(name, "reply" | "output") {
            let _ = app.emit(name, payload);
        }
    })
}

/// Whether this computer can be looked at and used from here.
#[tauri::command]
fn can_control() -> bool {
    desktopctl::available().is_ok()
}

/// Where `agent-desktop` replies are written for a moment before they are read.
fn scratch(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_cache_dir().map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn mac_apps(app: AppHandle) -> Result<Vec<String>, String> {
    desktopctl::apps(&scratch(&app)?)
}

#[tauri::command(async)]
fn mac_look(app: AppHandle, name: String) -> Result<Value, String> {
    desktopctl::look(&name, &scratch(&app)?)
}

/// Whether a suggested line is allowed, without running it.
#[tauri::command]
fn mac_check(line: String, target: String, refs: Vec<String>) -> Result<Vec<String>, String> {
    checked(&line, &target, &refs)
}

/// Allowed, and reaching only what was attached.
fn checked(line: &str, target: &str, refs: &[String]) -> Result<Vec<String>, String> {
    let args = desktopctl::parse(line)?;
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    desktopctl::fits(&args, target, &refs)?;
    Ok(args)
}

/// A JPEG of one app's window, or of the whole screen when the name is empty.
#[tauri::command(async)]
fn mac_shot(app: AppHandle, name: String) -> Result<String, String> {
    Ok(base64::engine::general_purpose::STANDARD.encode(desktopctl::shot(&name, &scratch(&app)?)?))
}

/// `target` is the app the refs in the line came from.
#[tauri::command(async)]
fn mac_act(app: AppHandle, line: String, target: String, refs: Vec<String>) -> Result<String, String> {
    checked(&line, &target, &refs)?;
    desktopctl::act(&line, &target, &scratch(&app)?)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![paired, pair, forget, call, can_control, mac_apps, mac_look, mac_check, mac_shot, mac_act])
        .run(tauri::generate_context!())
        .expect("could not start the window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_addresses_are_used() {
        assert_eq!(address(" 100.101.2.3 ").unwrap().to_string(), "100.101.2.3:8420");
        assert_eq!(address("127.0.0.1:9000").unwrap().port(), 9000);
        for bad in ["8.8.8.8", "192.168.1.2", "100.63.0.1", "100.101.2.3:9000", "example.com", ""] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }
}
