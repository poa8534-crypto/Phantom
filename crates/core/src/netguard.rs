//! Outbound guard: which addresses Phantom's own requests and the scope check treat as "this machine or
//! its private network", and the strict reading of a URL's host that curl and the scope check agree on.
//!
//! Internal addresses (loopback, link-local, private ranges, cloud metadata) are refused unless the
//! scope names them. Host names are resolved just before a request and every address is checked, and
//! curl is pinned to the checked address so DNS cannot answer differently a moment later.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

/// Names that always mean an internal address.
const INTERNAL_NAMES: &[&str] = &["localhost", "metadata", "metadata.google.internal", "instance-data",
    "instance-data.ec2.internal", "metadata.azure.com"];

/// Why an address is internal, or `None` for an ordinary public address.
pub fn internal_ip(ip: IpAddr) -> Option<&'static str> {
    match ip {
        IpAddr::V4(v4) => internal_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return internal_v4(v4);
            }
            let first = v6.segments()[0];
            if v6.is_loopback() {
                Some("loopback")
            } else if v6.is_unspecified() {
                Some("unspecified (this machine)")
            } else if first & 0xffc0 == 0xfe80 {
                Some("link-local")
            } else if first & 0xfe00 == 0xfc00 {
                Some("private (unique local)")
            } else if v6.is_multicast() {
                Some("multicast")
            } else if v6 == Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x254) {
                Some("cloud metadata")
            } else {
                // 64:ff9b::/96 embeds an IPv4 address (NAT64).
                let s = v6.segments();
                if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                    let o = v6.octets();
                    return internal_v4(Ipv4Addr::new(o[12], o[13], o[14], o[15]));
                }
                None
            }
        }
    }
}

fn internal_v4(ip: Ipv4Addr) -> Option<&'static str> {
    let o = ip.octets();
    if ip.is_loopback() {
        Some("loopback")
    } else if ip.is_unspecified() || o[0] == 0 {
        Some("unspecified (this machine)")
    } else if ip == Ipv4Addr::new(169, 254, 169, 254) || ip == Ipv4Addr::new(100, 100, 100, 200) {
        Some("cloud metadata")
    } else if ip.is_link_local() {
        Some("link-local")
    } else if ip.is_private() {
        Some("private")
    } else if o[0] == 100 && (o[1] & 0xc0) == 64 {
        Some("shared (carrier-grade NAT)")
    } else if ip.is_broadcast() || ip.is_multicast() || o[0] >= 240 {
        Some("broadcast or reserved")
    } else {
        None
    }
}

/// What a host part of a URL or a command word is.
#[derive(Debug, Clone, PartialEq)]
pub enum Host {
    Ip(IpAddr),
    Name(String),
}

/// A number-only host that is not a plain dotted quad: `127.1`, `2130706433`, `0x7f.0.0.1`, `017.0.0.1`.
/// The C resolver reads these as addresses; nothing legitimate writes them, so they are refused.
pub fn odd_numeric(host: &str) -> bool {
    let last = host.trim_end_matches('.').rsplit('.').next().unwrap_or("");
    let numeric_last = !last.is_empty()
        && (last.bytes().all(|b| b.is_ascii_digit())
            || (last.len() > 2 && last[..2].eq_ignore_ascii_case("0x") && last[2..].bytes().all(|b| b.is_ascii_hexdigit())));
    numeric_last && host.parse::<Ipv4Addr>().is_err()
}

/// Read a host as an address or a lower-case name. `[v6]` brackets are removed.
pub fn parse_host(host: &str) -> std::result::Result<Host, String> {
    let host = host.trim();
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        // A zone (`fe80::1%eth0`) is link-local anyway.
        let addr = inner.split('%').next().unwrap_or("");
        return addr.parse::<Ipv6Addr>().map(|a| Host::Ip(IpAddr::V6(a))).map_err(|_| format!("`{host}` is not an address"));
    }
    if let Ok(a) = host.parse::<IpAddr>() {
        return Ok(Host::Ip(a));
    }
    if odd_numeric(host) {
        return Err(format!("`{host}` is a non-standard way of writing an address; write it as four numbers"));
    }
    Ok(Host::Name(host.trim_end_matches('.').to_ascii_lowercase()))
}

/// Why a host is internal by its spelling alone (before any lookup).
pub fn internal_host(host: &Host) -> Option<&'static str> {
    match host {
        Host::Ip(ip) => internal_ip(*ip),
        Host::Name(n) => {
            if INTERNAL_NAMES.contains(&n.as_str()) || n.ends_with(".localhost") {
                Some("this machine or cloud metadata")
            } else {
                None
            }
        }
    }
}

/// A character that must never appear in the host part of a URL. curl and the scope check would read the
/// host differently: for `http://ok.test'@169.254.169.254/` the check saw `ok.test`, curl went to the
/// metadata address.
fn bad_char(c: char) -> bool {
    matches!(c, '\'' | '"' | '\\' | '`' | '<' | '>' | '{' | '}' | '|' | '^') || c.is_whitespace() || c.is_control()
}

/// The parts of a URL that decide where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub scheme: String,
    /// Without brackets for IPv6, lower case.
    pub host: String,
    pub port: u16,
    /// The host exactly as the URL writes it, which is what curl looks up (`--resolve` must match it).
    pub written: String,
}

/// Read `scheme://authority...` strictly, as curl will. Refuses user info (`@`), odd characters in the
/// authority and non-standard numeric hosts.
pub fn target(url: &str) -> std::result::Result<Target, String> {
    let (scheme, rest) = url.split_once("://").ok_or("the address has no scheme")?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return Err("only http:// and https:// addresses are allowed".into()),
    };
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if let Some(c) = authority.chars().find(|&c| bad_char(c)) {
        return Err(format!("the address has {c:?} in its host part"));
    }
    if authority.contains('@') {
        return Err("addresses with a user name (`user@host`) are not sent; put credentials in an Authorization header".into());
    }
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let (h, tail) = after.split_once(']').ok_or("an IPv6 address is missing `]`")?;
        (format!("[{h}]"), tail.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        }
    };
    let port = match port {
        None | Some("") => default_port,
        Some(p) => p.parse::<u16>().map_err(|_| format!("`{p}` is not a port"))?,
    };
    if host.is_empty() {
        return Err("the address has no host".into());
    }
    // A name curl would change before looking it up (a trailing dot, `%` escapes, non-ASCII letters it
    // turns into punycode) would not match the pinned `--resolve` entry, and curl would ask DNS itself.
    if !host.starts_with('[')
        && host.parse::<IpAddr>().is_err()
        && (host.ends_with('.') || host.split('.').any(str::is_empty)
            || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
    {
        return Err(format!("`{host}` is not a plain host name (letters, digits, `-`, `_` and dots)"));
    }
    let written = host.trim_start_matches('[').trim_end_matches(']').to_string();
    let host = match parse_host(&host)? {
        Host::Ip(IpAddr::V6(a)) => a.to_string(),
        Host::Ip(a) => a.to_string(),
        Host::Name(n) => n,
    };
    Ok(Target { scheme, host, port, written })
}

/// Looks up a name. Tests pass their own, so they never send a DNS query.
pub type Resolver<'a> = &'a dyn Fn(&str, u16) -> std::io::Result<Vec<IpAddr>>;

pub fn system_resolver(host: &str, port: u16) -> std::io::Result<Vec<IpAddr>> {
    Ok((host, port).to_socket_addrs()?.map(|a| a.ip()).collect())
}

/// Where curl must connect for `target`: `--resolve host:port:address`. `None` for a literal address.
#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    /// As the URL writes it.
    pub host: String,
    pub port: u16,
    pub addr: IpAddr,
}

impl Pin {
    pub fn curl_args(&self) -> [String; 2] {
        let addr = match self.addr {
            IpAddr::V6(a) => format!("[{a}]"),
            IpAddr::V4(a) => a.to_string(),
        };
        ["--resolve".into(), format!("{}:{}:{addr}", self.host, self.port)]
    }
}

/// Resolve `target` and check every address. `explicit(ip)` says whether the scope names that address,
/// which is the only way an internal address is allowed.
pub fn pin(target: &Target, explicit: &dyn Fn(IpAddr) -> bool, resolve: Resolver) -> std::result::Result<Option<Pin>, String> {
    if let Host::Ip(ip) = parse_host(&target.host)? {
        return match internal_ip(ip) {
            Some(why) if !explicit(ip) => Err(format!("{ip} is {why}; add it to the scope to allow it")),
            _ => Ok(None),
        };
    }
    let found = resolve(&target.host, target.port).map_err(|e| format!("cannot look up `{}`: {e}", target.host))?;
    let first = *found.first().ok_or_else(|| format!("`{}` has no address", target.host))?;
    for ip in &found {
        if let Some(why) = internal_ip(*ip)
            && !explicit(*ip)
        {
            return Err(format!("`{}` resolves to {ip}, which is {why}; add {ip} to the scope to allow it", target.host));
        }
    }
    Ok(Some(Pin { host: target.written.clone(), port: target.port, addr: first }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_addresses() {
        for a in ["127.0.0.1", "127.9.9.9", "0.0.0.0", "10.0.0.1", "172.16.5.5", "192.168.1.1", "169.254.169.254",
            "169.254.1.1", "100.64.0.1", "::1", "::", "fe80::1", "fd00::1", "::ffff:127.0.0.1", "::ffff:169.254.169.254",
            "64:ff9b::7f00:1", "fd00:ec2::254", "255.255.255.255", "224.0.0.1"] {
            assert!(internal_ip(a.parse().unwrap()).is_some(), "{a}");
        }
        for a in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111"] {
            assert!(internal_ip(a.parse().unwrap()).is_none(), "{a}");
        }
    }

    #[test]
    fn odd_numbers_are_refused() {
        for h in ["127.1", "2130706433", "0x7f.0.0.1", "0x7f000001", "017.0.0.1", "127.0.1", "0177.0.0.01"] {
            assert!(parse_host(h).is_err(), "{h}");
        }
        assert_eq!(parse_host("127.attacker.example"), Ok(Host::Name("127.attacker.example".into())));
        assert_eq!(internal_host(&parse_host("127.attacker.example").unwrap()), None);
        assert!(internal_host(&parse_host("LocalHost.").unwrap()).is_some());
        assert!(internal_host(&parse_host("a.b.localhost").unwrap()).is_some());
        assert!(internal_host(&parse_host("[::ffff:7f00:1]").unwrap()).is_some());
        assert!(!odd_numeric("1e100.net") && !odd_numeric("10.0.0.1"));
    }

    #[test]
    fn urls_are_read_strictly() {
        let t = target("HTTP://Example.TEST:8080/a?b").unwrap();
        assert_eq!(t, Target { scheme: "http".into(), host: "example.test".into(), port: 8080, written: "Example.TEST".into() });
        assert_eq!(target("https://[::1]/").unwrap().host, "::1");
        assert_eq!(target("https://a.test").unwrap().port, 443);
        for bad in ["http://in-scope.test'@169.254.169.254/latest", "http://in-scope.test\"@x/", "http://a\\@b/",
            "http://a b/", "http://a\tb/", "http://user@host/", "http://a\u{7f}b/", "file:///etc/passwd",
            "gopher://x/", "http://127.1/", "http:///x", "http://a.test:99999/", "http://chal.test./",
            "http://ch%61l.test/", "http://bücher.test/", "http://a..b/"] {
            assert!(target(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn names_are_resolved_and_pinned() {
        let fake = |h: &str, _: u16| -> std::io::Result<Vec<IpAddr>> {
            Ok(match h {
                "rebind.test" => vec!["93.184.216.34".parse().unwrap(), "127.0.0.1".parse().unwrap()],
                "meta.test" => vec!["169.254.169.254".parse().unwrap()],
                _ => vec!["93.184.216.34".parse().unwrap()],
            })
        };
        let none = |_: IpAddr| false;
        let p = pin(&target("http://ok.test/").unwrap(), &none, &fake).unwrap().unwrap();
        assert_eq!(p.curl_args(), ["--resolve".to_string(), "ok.test:80:93.184.216.34".into()]);
        assert!(pin(&target("http://rebind.test/").unwrap(), &none, &fake).unwrap_err().contains("127.0.0.1"));
        assert!(pin(&target("http://meta.test/").unwrap(), &none, &fake).is_err());
        assert!(pin(&target("http://10.0.0.5/").unwrap(), &none, &fake).is_err());
        let lab = |ip: IpAddr| ip == "10.0.0.5".parse::<IpAddr>().unwrap();
        assert_eq!(pin(&target("http://10.0.0.5/").unwrap(), &lab, &fake), Ok(None));
        assert_eq!(pin(&target("http://8.8.8.8/").unwrap(), &none, &fake), Ok(None));
    }
}
