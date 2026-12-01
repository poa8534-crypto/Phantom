//! Which hosts a challenge or engagement allows.
//!
//! This reads the words of a command to find addresses. It catches mistakes and
//! careless suggestions. It is not a firewall: a script can still connect anywhere.

use crate::store::Challenge;
use std::net::Ipv4Addr;

/// Host names and addresses named anywhere in one word of a command.
fn hosts_in(word: &str) -> Vec<String> {
    let mut found = Vec::new();
    // The part after `://`, up to the path, without user info or port.
    for (at, _) in word.match_indices("://") {
        let rest = &word[at + 3..];
        let end = rest.find(['/', '?', '#', '\'', '"', ' ']).unwrap_or(rest.len());
        let authority = rest[..end].rsplit('@').next().unwrap_or("");
        let host = authority.strip_prefix('[').and_then(|a| a.split(']').next()).unwrap_or_else(|| authority.split(':').next().unwrap_or(""));
        if !host.is_empty() {
            found.push(host.to_ascii_lowercase());
        }
    }
    if found.is_empty() {
        let value = word.rsplit('=').next().unwrap_or(word);
        let bare = value.rsplit('@').next().unwrap_or(value);
        let bare = bare.split(['/', ':']).next().unwrap_or("");
        if bare.parse::<Ipv4Addr>().is_ok() || looks_like_host(bare) {
            found.push(bare.to_ascii_lowercase());
        }
    }
    found
}

/// `name.tld`, where the ending is not a common file extension.
fn looks_like_host(text: &str) -> bool {
    const FILES: &[&str] = &["bin", "txt", "png", "jpg", "jpeg", "gif", "pdf", "zip", "gz", "tar", "pcap", "pcapng",
        "py", "sh", "c", "h", "js", "json", "xml", "html", "php", "log", "elf", "exe", "dll", "so", "img", "raw",
        "dat", "db", "sqlite", "key", "pem", "enc", "out", "o", "wav", "mp3", "mp4", "apk", "jar", "class",
        "md", "csv", "yaml", "yml", "toml", "conf", "cfg", "bak", "old", "7z", "rar", "iso", "dmp", "vmem", "lst"];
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
        rules.extend(hosts_in(&c.target));
    }
    rules
}

fn allowed(host: &str, rules: &[String]) -> bool {
    if host == "localhost" || host == "::1" || host.starts_with("127.") {
        return true;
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
    // A CTF challenge with no scope and no web target has nothing to compare with.
    if rules.is_empty() {
        return Ok(());
    }
    for word in words {
        for host in hosts_in(word) {
            if !allowed(&host, &rules) {
                return Err(format!("`{host}` is not in this challenge's scope"));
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
        for ok in ["http://10.1.2.3/a", "10.9.4.4", "api.lab.test", "http://localhost:1", "dump.pcap", "-n", "--url=http://10.9.0.1/"] {
            assert!(check(&c, &[ok], "2026-01-01").is_ok(), "{ok}");
        }
        for bad in ["http://evil.com/", "8.8.8.8", "user@other.org", "--url=http://10.2.0.1", "http://10.1.2.3@evil.com/", "lab.test.evil.com"] {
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
}
