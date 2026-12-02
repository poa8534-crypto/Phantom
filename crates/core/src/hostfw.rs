//! Whether a host firewall looks active, read without root.
//!
//! Without root the rules themselves cannot be listed, so this reads what is readable: the marker
//! `scripts/host-firewall.sh --apply` leaves in /run (only root can write there; it goes at reboot, as
//! the rules do), and whether a firewall service runs with a configuration that actually drops
//! something. It says "active" or "unknown", never "off".

use serde_json::{Value, json};
use std::process::{Command, Stdio};

/// Written by `scripts/host-firewall.sh --apply`, removed by `--remove`.
const MARKER: &str = "/run/phantom_guard.loaded";

/// `{"state": "active" | "unknown", "detail": ...}`.
pub fn status() -> Value {
    let running = |unit: &str| {
        Command::new("systemctl")
            .args(["is-active", "--quiet", unit])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    let read = |path: &str| std::fs::read_to_string(path).ok();
    status_with(&running, &read)
}

/// Whether an nftables configuration has an input chain that drops by default.
fn drops_input(conf: &str) -> bool {
    conf.split("chain").skip(1).any(|chain| {
        let chain = chain.split('}').next().unwrap_or("");
        chain.contains("hook input") && chain.replace(char::is_whitespace, "").contains("policydrop")
    })
}

fn status_with(running: &dyn Fn(&str) -> bool, read: &dyn Fn(&str) -> Option<String>) -> Value {
    let found = if read(MARKER).is_some() {
        Some("Phantom's ruleset (scripts/host-firewall.sh) was loaded since the last boot")
    } else if running("firewalld") {
        Some("the firewalld service is running")
    } else if running("ufw") && read("/etc/ufw/ufw.conf").is_some_and(|c| c.lines().any(|l| l.trim() == "ENABLED=yes")) {
        Some("ufw is enabled")
    } else if running("nftables") && read("/etc/nftables.conf").is_some_and(|c| drops_input(&c)) {
        Some("the nftables service loads a ruleset that drops inbound by default")
    } else {
        None
    };
    match found {
        Some(why) => json!({"state": "active", "detail": why}),
        None => json!({"state": "unknown",
            "detail": "no firewall that drops inbound could be seen; rules loaded by hand cannot be read \
                       without root. scripts/host-firewall.sh prints a default-deny ruleset to load with sudo"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_active_only_when_something_is_dropped() {
        let none = |_: &str| None;
        assert_eq!(status_with(&|s| s == "firewalld", &none)["state"], "active");
        assert_eq!(status_with(&|_| false, &none)["state"], "unknown");
        // ufw's unit is "active" even when ufw is disabled.
        let ufw = |on: &'static str| move |p: &str| (p == "/etc/ufw/ufw.conf").then(|| format!("ENABLED={on}\n"));
        assert_eq!(status_with(&|s| s == "ufw", &ufw("no"))["state"], "unknown");
        assert_eq!(status_with(&|s| s == "ufw", &ufw("yes"))["state"], "active");
        // Debian's stock nftables.conf accepts everything.
        let stock = "flush ruleset\ntable inet filter {\n\tchain input {\n\t\ttype filter hook input priority filter;\n\t}\n}\n";
        let strict = "table inet f {\n chain input {\n  type filter hook input priority 0; policy drop;\n }\n}\n";
        let nft = |conf: &'static str| move |p: &str| (p == "/etc/nftables.conf").then(|| conf.to_string());
        assert_eq!(status_with(&|s| s == "nftables", &nft(stock))["state"], "unknown");
        assert_eq!(status_with(&|s| s == "nftables", &nft(strict))["state"], "active");
        assert_eq!(status_with(&|_| false, &|p: &str| (p == MARKER).then(String::new))["state"], "active");
        let real = status();
        assert!(real["state"] == "active" || real["state"] == "unknown");
    }
}
