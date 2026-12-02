//! Whether a host firewall looks active, read without root.
//!
//! Without root the rules themselves cannot be listed, so this reads what is readable: the marker
//! `scripts/host-firewall.sh --apply` and its boot unit leave in /run (only root can write there; it goes
//! at reboot, as the rules do), whether that unit is enabled (`--install`), and whether a firewall
//! service runs with a configuration that actually drops something. It says "active" (with
//! `persistent` when the boot unit is enabled and loaded) or "unknown", never "off".

use serde_json::{Value, json};
use std::process::{Command, Stdio};

/// Written by `scripts/host-firewall.sh --apply` and by its unit, removed by `--remove`/`--uninstall`.
const MARKER: &str = "/run/phantom_guard.loaded";

/// The boot unit `scripts/host-firewall.sh --install` writes and enables.
const UNIT: &str = "phantom-host-firewall.service";

/// `{"state": "active" | "unknown", "persistent": bool, "detail": ...}`.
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
    // `is-enabled` exits 0 for static, alias and indirect units too; only "enabled" means started at boot.
    let enabled = |unit: &str| {
        Command::new("systemctl")
            .args(["is-enabled", unit])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled")
    };
    let read = |path: &str| std::fs::read_to_string(path).ok();
    status_with(&running, &enabled, &read)
}

/// Whether an nftables configuration has an input chain that drops by default.
fn drops_input(conf: &str) -> bool {
    conf.split("chain").skip(1).any(|chain| {
        let chain = chain.split('}').next().unwrap_or("");
        chain.contains("hook input") && chain.replace(char::is_whitespace, "").contains("policydrop")
    })
}

fn status_with(
    running: &dyn Fn(&str) -> bool,
    enabled: &dyn Fn(&str) -> bool,
    read: &dyn Fn(&str) -> Option<String>,
) -> Value {
    let ours = read(MARKER).is_some() || running(UNIT);
    // Enabled alone is not enough: a unit that failed to load the rules must not read as active.
    if ours && enabled(UNIT) {
        return json!({"state": "active", "persistent": true,
            "detail": "Phantom's ruleset is loaded and phantom-host-firewall.service loads it at every boot"});
    }
    let found = if ours {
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
        Some(why) => json!({"state": "active", "persistent": false, "detail": why}),
        None => json!({"state": "unknown", "persistent": false,
            "detail": "no firewall that drops inbound could be seen; rules loaded by hand cannot be read \
                       without root. `sudo scripts/host-firewall.sh --install` loads a default-deny ruleset at every boot"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_active_only_when_something_is_dropped() {
        let none = |_: &str| None;
        let off = |_: &str| false;
        let status_with = |running: &dyn Fn(&str) -> bool, read: &dyn Fn(&str) -> Option<String>| status_with(running, &off, read);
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

    #[test]
    fn persistent_only_when_the_boot_unit_is_enabled_and_loaded() {
        let unit = |s: &str| s == UNIT;
        let off = |_: &str| false;
        let none = |_: &str| None;
        let marker = |p: &str| (p == MARKER).then(String::new);
        // Installed and loaded.
        let s = status_with(&unit, &unit, &none);
        assert_eq!((s["state"].as_str(), s["persistent"].as_bool()), (Some("active"), Some(true)));
        let s = status_with(&off, &unit, &marker);
        assert_eq!(s["persistent"], true);
        // Loaded with --apply only: until reboot.
        let s = status_with(&off, &off, &marker);
        assert_eq!((s["state"].as_str(), s["persistent"].as_bool()), (Some("active"), Some(false)));
        // Enabled but it failed to load: not active at all.
        let s = status_with(&off, &unit, &none);
        assert_eq!((s["state"].as_str(), s["persistent"].as_bool()), (Some("unknown"), Some(false)));
        // Another firewall is active but not "persistent" in Phantom's sense.
        assert_eq!(status_with(&|s| s == "firewalld", &off, &none)["persistent"], false);
    }
}
