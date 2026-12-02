//! Which hosts a challenge or engagement allows.
//!
//! This reads the words of a command to find addresses. It catches mistakes and
//! careless suggestions. It is not a firewall: a script can still connect anywhere.
//! Addresses of this machine and of private networks (see `netguard`) need an explicit
//! scope entry. Phantom's own web requests are also resolved and pinned (`check_and_pin`).

use crate::netguard::{self, Host};
use crate::store::Challenge;
use std::net::{IpAddr, Ipv4Addr};

/// What `inet_aton` makes of a number-only word (`127.1`, `0x7f000001`, `017.0.0.1`).
fn inet_aton(text: &str) -> Option<Ipv4Addr> {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() > 4 {
        return None;
    }
    let mut values = Vec::new();
    for p in &parts {
        let v = if let Some(hex) = p.strip_prefix("0x").or_else(|| p.strip_prefix("0X")) {
            u32::from_str_radix(hex, 16).ok()?
        } else if p.len() > 1 && p.starts_with('0') {
            u32::from_str_radix(&p[1..], 8).ok()?
        } else {
            p.parse::<u32>().ok()?
        };
        values.push(v);
    }
    let (last, head) = values.split_last()?;
    if head.iter().any(|&v| v > 255) {
        return None;
    }
    let bits = 8 * (4 - head.len() as u32);
    if bits < 32 && *last >= 1 << bits {
        return None;
    }
    let high = head.iter().enumerate().fold(0u32, |acc, (i, &v)| acc | v << (24 - 8 * i as u32));
    Some(Ipv4Addr::from(high | last))
}

/// A character that makes the scope check and curl disagree about where a host ends.
fn odd(c: char) -> bool {
    matches!(c, '\'' | '"' | '\\' | '`') || c.is_whitespace() || c.is_control()
}

/// Host names and addresses named anywhere in one word of a command. An error means the word hides
/// where it goes (odd characters before `@`, a non-standard numeric address).
pub(crate) fn hosts_in(word: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for (at, _) in word.match_indices("://") {
        // A word that is a URL from its first character is read exactly as curl reads it: the host
        // ends only at `/`, `?` or `#`. A URL inside other text (`url=...`, code) ends at the first
        // character that cannot be part of a host.
        let whole = at > 0 && word[..at].bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b));
        let rest = &word[at + 3..];
        let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
        let host_port = match authority.split_once('@') {
            Some((user, host)) => {
                if host.contains('@') || user.contains(odd) {
                    return Err(format!("`{word}` hides its host behind odd characters before `@`"));
                }
                host
            }
            None => authority,
        };
        let host_port = if whole {
            if host_port.contains(odd) {
                return Err(format!("`{word}` has odd characters in its host"));
            }
            host_port
        } else {
            &host_port[..host_port.find(|c: char| odd(c) || "),;<>".contains(c)).unwrap_or(host_port.len())]
        };
        let host = match host_port.strip_prefix('[') {
            Some(v6) => format!("[{}]", v6.split(']').next().unwrap_or("")),
            None => host_port.split(':').next().unwrap_or("").to_string(),
        };
        if !host.is_empty() {
            netguard::parse_host(&host)?;
            found.push(host.to_ascii_lowercase());
        }
    }
    if found.is_empty() {
        let value = word.rsplit('=').next().unwrap_or(word);
        let bare = value.rsplit('@').next().unwrap_or(value);
        let bare = bare.split(['/', ':']).next().unwrap_or("");
        // `nc 127.1 80` reaches this machine. Plain numbers and short decimals (`0.5`, `10.5`) are
        // ordinary arguments, so only the unmistakable forms are refused.
        if netguard::odd_numeric(bare)
            && let Some(means) = inet_aton(bare)
        {
            let hex = bare.contains("0x") || bare.contains("0X");
            let dotted = bare.matches('.').count() >= 2 || (bare.contains('.') && means.is_loopback());
            let number = !bare.contains('.')
                && netguard::internal_ip(means.into()).is_some_and(|w| w == "loopback" || w == "cloud metadata");
            if hex || dotted || number {
                return Err(format!("`{bare}` is a non-standard way of writing {means}; write it as four numbers"));
            }
        }
        if bare.parse::<Ipv4Addr>().is_ok() || looks_like_host(bare) {
            found.push(bare.to_ascii_lowercase());
        }
    }
    Ok(found)
}

/// Whether any word names a host or an address (or hides one).
pub fn names_a_host(words: &[&str]) -> bool {
    words.iter().any(|w| hosts_in(w).map_or(true, |h| !h.is_empty()))
}

/// `name.tld`, where the ending is not a common file extension.
fn looks_like_host(text: &str) -> bool {
    const FILES: &[&str] = &["bin", "txt", "png", "jpg", "jpeg", "gif", "pdf", "zip", "gz", "tar", "pcap", "pcapng",
        "py", "sh", "c", "h", "js", "json", "xml", "html", "php", "log", "elf", "exe", "dll", "so", "img", "raw",
        "dat", "db", "sqlite", "key", "pem", "enc", "out", "o", "wav", "mp3", "mp4", "apk", "jar", "class",
        "nmap", "gnmap", "md", "csv", "yaml", "yml", "toml", "conf", "cfg", "bak", "old", "7z", "rar", "iso", "dmp", "vmem", "lst"];
    let Some((name, ending)) = text.rsplit_once('.') else { return false };
    !name.is_empty()
        && !text.starts_with(['.', '-'])
        && ending.len() >= 2
        && ending.bytes().all(|b| b.is_ascii_alphabetic())
        && !FILES.contains(&ending.to_ascii_lowercase().as_str())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
}

fn in_network(address: Ipv4Addr, rule: &str) -> bool {
    let Some((base, bits)) = rule.split_once('/') else { return false };
    let (Ok(base), Ok(bits)) = (base.parse::<Ipv4Addr>(), bits.parse::<u32>()) else { return false };
    if bits > 32 {
        return false;
    }
    let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
    u32::from(address) & mask == u32::from(base) & mask
}

/// Lines of the scope list, plus the host of the target.
pub fn rules(c: &Challenge) -> Vec<String> {
    let mut rules: Vec<String> = c
        .scope
        .lines()
        .flat_map(|l| l.split([',', ' ']))
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    if c.kind == "ctf" {
        rules.extend(hosts_in(&c.target).unwrap_or_default());
    }
    rules
}

/// Whether the rules name this internal address themselves. `localhost` or any loopback entry allows
/// every loopback spelling.
fn explicit(ip: IpAddr, rules: &[String]) -> bool {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    };
    rules.iter().any(|rule| {
        let bare = rule.trim_start_matches('[').trim_end_matches(']');
        let base = bare.split('/').next().and_then(|r| r.parse::<IpAddr>().ok());
        if ip.is_loopback() && (rule == "localhost" || base.is_some_and(|r| r.is_loopback())) {
            return true;
        }
        bare.parse::<IpAddr>().is_ok_and(|r| r == ip) || matches!(ip, IpAddr::V4(a) if in_network(a, rule))
    })
}

pub(crate) fn allowed(host: &str, rules: &[String]) -> bool {
    let Ok(parsed) = netguard::parse_host(host) else { return false };
    if netguard::internal_host(&parsed).is_some() {
        return match parsed {
            Host::Ip(ip) => explicit(ip, rules),
            Host::Name(name) => {
                rules.contains(&name)
                    || ((name == "localhost" || name.ends_with(".localhost")) && explicit(Ipv4Addr::LOCALHOST.into(), rules))
            }
        };
    }
    rules.iter().any(|rule| {
        if let Some(suffix) = rule.strip_prefix("*.") {
            return host.ends_with(&format!(".{suffix}"));
        }
        host == rule || host.parse::<Ipv4Addr>().is_ok_and(|a| in_network(a, rule))
    })
}

/// `today` is `YYYY-MM-DD`. Returns why the words may not be run.
pub fn check(c: &Challenge, words: &[&str], today: &str) -> Result<(), String> {
    let engagement = c.kind == "engagement";
    let rules = rules(c);
    if engagement {
        if c.authorised_by.trim().is_empty() {
            return Err("record who authorised this engagement before running anything".into());
        }
        if c.authorised_until.len() != 10 || c.authorised_until.as_str() < today {
            return Err("the authorisation has no valid end date or has expired".into());
        }
        if rules.is_empty() {
            return Err("list the hosts that are in scope before running anything".into());
        }
    }
    for word in words {
        for host in hosts_in(word)? {
            let internal = netguard::parse_host(&host).ok().and_then(|h| netguard::internal_host(&h));
            // A CTF challenge with no scope and no web target allows public hosts, never internal ones.
            if rules.is_empty() && internal.is_none() {
                continue;
            }
            if !allowed(&host, &rules) {
                return Err(match internal {
                    Some(why) => format!("`{host}` is {why}; add it to the scope to allow it"),
                    None => format!("`{host}` is not in this challenge's scope"),
                });
            }
        }
    }
    Ok(())
}

/// For a request Phantom sends itself: the strict reading of the URL, the scope check, then a lookup
/// whose every address is checked. Returns where curl must connect (`--resolve`).
pub fn check_and_pin(c: &Challenge, url: &str, today: &str, resolve: netguard::Resolver) -> Result<Option<netguard::Pin>, String> {
    let target = netguard::target(url.trim())?;
    check(c, &[url.trim()], today)?;
    let rules = rules(c);
    netguard::pin(&target, &|ip| explicit(ip, &rules), resolve)
}

/// For a tool Phantom starts: `check`, then each host name the command names is looked up and every
/// address checked, so a public-looking name cannot lead the tool to this machine or the private network.
/// A name that does not resolve is left to the tool, which will fail on its own. (The tool looks the name
/// up again itself; this narrows DNS rebinding for tools, it cannot pin them.)
pub fn check_resolved(c: &Challenge, words: &[&str], today: &str, resolve: netguard::Resolver) -> Result<(), String> {
    check(c, words, today)?;
    let rules = rules(c);
    for word in words {
        for host in hosts_in(word)? {
            let Ok(Host::Name(name)) = netguard::parse_host(&host) else { continue };
            for ip in resolve(&name, 0).unwrap_or_default() {
                if let Some(why) = netguard::internal_ip(ip)
                    && !explicit(ip, &rules)
                {
                    return Err(format!("`{name}` resolves to {ip}, which is {why}; add {ip} to the scope to allow it"));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn keeps_commands_in_scope() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        assert!(check(&c, &["curl", "http://anything.example"], "2026-01-01").is_ok());
        c.target = "http://10.1.2.3:8080/x".into();
        c.scope = "*.lab.test\n10.9.0.0/16".into();
        for ok in ["http://10.1.2.3/a", "10.9.4.4", "api.lab.test", "dump.pcap", "-n", "--url=http://10.9.0.1/"] {
            assert!(check(&c, &[ok], "2026-01-01").is_ok(), "{ok}");
        }
        // `http://localhost:1` used to pass without being in scope: that was the hole.
        for bad in ["http://evil.com/", "8.8.8.8", "user@other.org", "--url=http://10.2.0.1", "http://10.1.2.3@evil.com/",
            "lab.test.evil.com", "http://localhost:1"] {
            assert!(check(&c, &[bad], "2026-01-01").is_err(), "{bad}");
        }
        c.kind = "engagement".into();
        assert!(check(&c, &["ls"], "2026-01-01").is_err());
        c.authorised_by = "Client lead".into();
        c.authorised_until = "2026-01-31".into();
        assert!(check(&c, &["nmap", "10.9.1.1"], "2026-01-31").is_ok());
        assert!(check(&c, &["ls"], "2026-02-01").is_err());
        // The target is not scope by itself for an engagement.
        assert!(check(&c, &["10.1.2.3"], "2026-01-01").is_err());
    }

    /// The reviewer's inputs: the scope check stopped at `'`, curl did not.
    #[test]
    fn a_quote_before_at_does_not_hide_the_host() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        c.target = "http://in-scope.test/".into();
        for bad in ["http://in-scope.test'@169.254.169.254/latest", "http://in-scope.test\"@169.254.169.254/",
            "http://in-scope.test\\@169.254.169.254/", "http://in-scope.test @169.254.169.254/",
            "http://a@in-scope.test@169.254.169.254/", "http://in-scope.test'/", "--url=http://x'@169.254.169.254/"] {
            assert!(check(&c, &["curl", bad], "2026-01-01").is_err(), "{bad}");
        }
        // The redirect a hostile in-scope server might send is refused the same way.
        let hop = "http://target'@169.254.169.254/";
        assert!(check(&c, &[hop], "2026-01-01").is_err());
        assert!(check_and_pin(&c, hop, "2026-01-01", &|_, _| Ok(vec![])).is_err());
        // Code that merely contains a URL in quotes still works.
        assert!(check(&c, &["python3", "-c", "import requests; requests.get('http://in-scope.test/a')"], "2026-01-01").is_ok());
        assert!(check(&c, &["http://in-scope.test/a?next='x'"], "2026-01-01").is_ok());
    }

    #[test]
    fn this_machine_needs_an_explicit_entry() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        // `127.attacker.example` is a name, not this machine; with no scope a public name is fine.
        assert!(check(&c, &["http://127.attacker.example/"], "2026-01-01").is_ok());
        for bad in ["http://127.0.0.1:8080/", "http://localhost/", "http://LOCALHOST./", "http://a.localhost/", "http://[::1]/",
            "http://0.0.0.0:22/", "http://169.254.169.254/latest", "http://[fe80::1]/", "http://192.168.1.1/",
            "http://metadata.google.internal/", "http://127.1/", "http://2130706433/", "http://0x7f.0.0.1/",
            "http://[::ffff:127.0.0.1]/", "127.0.0.1", "127.1", "0x7f000001", "2130706433"] {
            assert!(check(&c, &["curl", bad], "2026-01-01").is_err(), "{bad}");
        }
        // Ordinary numbers are not addresses.
        for ok in ["0.5", "10.5", "4444", "100000000", "v1.2"] {
            assert!(check(&c, &["prog", ok], "2026-01-01").is_ok(), "{ok}");
        }
        c.target = "http://localhost:8080/".into();
        for ok in ["http://127.0.0.1:8080/", "http://localhost:9/", "127.0.0.1", "http://[::1]/"] {
            assert!(check(&c, &[ok], "2026-01-01").is_ok(), "{ok}");
        }
        assert!(check(&c, &["http://169.254.169.254/"], "2026-01-01").is_err());
        c.scope = "192.168.56.0/24".into();
        assert!(check(&c, &["http://192.168.56.7/"], "2026-01-01").is_ok());
        assert!(check(&c, &["http://192.168.57.7/"], "2026-01-01").is_err());
    }

    #[test]
    fn requests_are_pinned_to_checked_addresses() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        c.target = "http://chal.test/".into();
        let dns = |h: &str, _: u16| -> std::io::Result<Vec<IpAddr>> {
            Ok(vec![if h == "chal.test" { "127.0.0.1" } else { "93.184.216.34" }.parse().unwrap()])
        };
        // A public-looking target that resolves to this machine (DNS rebinding) is refused.
        let err = check_and_pin(&c, "http://chal.test/", "2026-01-01", &dns).unwrap_err();
        assert!(err.contains("127.0.0.1"), "{err}");
        c.scope = "127.0.0.1".into();
        assert!(check_and_pin(&c, "http://chal.test/", "2026-01-01", &dns).unwrap().is_some());
        c.target = "http://ok.test/".into();
        c.scope.clear();
        let pin = check_and_pin(&c, "http://ok.test:81/x", "2026-01-01", &dns).unwrap().unwrap();
        assert_eq!(pin.curl_args()[1], "ok.test:81:93.184.216.34");
    }

    #[test]
    fn tool_targets_are_resolved() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        c.target = "http://box.test/".into();
        let dns = |h: &str, _: u16| -> std::io::Result<Vec<IpAddr>> {
            match h {
                "box.test" => Ok(vec!["10.10.11.5".parse().unwrap()]),
                _ => Err(std::io::Error::other("no such name")),
            }
        };
        let err = check_resolved(&c, &["nmap", "box.test"], "2026-01-01", &dns).unwrap_err();
        assert!(err.contains("10.10.11.5"), "{err}");
        c.scope = "10.10.11.0/24".into();
        assert!(check_resolved(&c, &["nmap", "box.test"], "2026-01-01", &dns).is_ok());
        // A name that does not resolve is the tool's problem.
        c.scope = "*.test".into();
        assert!(check_resolved(&c, &["nmap", "gone.test"], "2026-01-01", &dns).is_ok());
    }

    #[test]
    fn reads_numeric_forms_like_the_c_library() {
        assert_eq!(inet_aton("127.1"), Some(Ipv4Addr::new(127, 0, 0, 1)));
        assert_eq!(inet_aton("0x7f.0.0.1"), Some(Ipv4Addr::new(127, 0, 0, 1)));
        assert_eq!(inet_aton("017.0.0.1"), Some(Ipv4Addr::new(15, 0, 0, 1)));
        assert_eq!(inet_aton("2130706433"), Some(Ipv4Addr::new(127, 0, 0, 1)));
        assert_eq!(inet_aton("1.2.3.4.5"), None);
    }
}
