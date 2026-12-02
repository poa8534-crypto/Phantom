//! Listener audit: which TCP ports Phantom's own process tree is listening on.
//!
//! Read from `/proc/net/tcp{,6}` (listening sockets and their inodes) and
//! `/proc/<pid>/fd` (which process holds which socket inode). No root needed.
//! Only this network namespace is read: a child inside the offline sandbox has
//! its own namespace with no way out, so its sockets are not exposed anyway.

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

/// One listening TCP socket.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Listener {
    pub pid: u32,
    pub addr: IpAddr,
    pub port: u16,
}

impl Listener {
    /// Reachable from other machines: bound to anything but a loopback address.
    pub fn exposed(&self) -> bool {
        !is_loopback(self.addr)
    }
}

pub fn is_loopback(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
    }
}

/// TCP state "LISTEN" in `/proc/net/tcp`.
const LISTEN: &str = "0A";

/// Listening sockets in one `/proc/net/tcp` or `tcp6` table: inode -> address.
pub fn parse_table(text: &str) -> HashMap<u64, (IpAddr, u16)> {
    let mut out = HashMap::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 || fields[3] != LISTEN {
            continue;
        }
        let (Some(local), Ok(inode)) = (parse_address(fields[1]), fields[9].parse::<u64>()) else {
            continue;
        };
        if inode != 0 {
            out.insert(inode, local);
        }
    }
    out
}

/// `0100007F:1F90` or the 32-digit IPv6 form. The kernel prints each 32-bit word
/// in host byte order.
fn parse_address(text: &str) -> Option<(IpAddr, u16)> {
    let (ip, port) = text.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let word = |s: &str| u32::from_str_radix(s, 16).ok().map(u32::to_ne_bytes);
    let addr = match ip.len() {
        8 => IpAddr::V4(Ipv4Addr::from(word(ip)?)),
        32 => {
            let mut bytes = [0u8; 16];
            for i in 0..4 {
                bytes[i * 4..i * 4 + 4].copy_from_slice(&word(&ip[i * 8..i * 8 + 8])?);
            }
            IpAddr::V6(Ipv6Addr::from(bytes))
        }
        _ => return None,
    };
    Some((addr, port))
}

/// Every listening TCP socket in this network namespace, by inode.
pub fn listening_sockets() -> HashMap<u64, (IpAddr, u16)> {
    let mut all = HashMap::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(text) = std::fs::read_to_string(table) {
            all.extend(parse_table(&text));
        }
    }
    all
}

/// Whether anything listens on this loopback port (no connection is made).
pub fn loopback_port_open(port: u16) -> bool {
    listening_sockets().values().any(|(addr, p)| *p == port && (is_loopback(*addr) || addr.is_unspecified()))
}

/// Parent of a process, from `/proc/<pid>/stat` (the name may hold spaces and parentheses).
fn parent_of(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// `root` and every process below it.
pub fn tree(root: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            if let Some(parent) = std::fs::read_to_string(entry.path().join("stat")).ok().as_deref().and_then(parent_of) {
                children.entry(parent).or_default().push(pid);
            }
        }
    }
    let mut out = vec![root];
    let mut seen = HashSet::from([root]);
    let mut queue = VecDeque::from([root]);
    while let Some(pid) = queue.pop_front() {
        for &child in children.get(&pid).map(Vec::as_slice).unwrap_or(&[]) {
            if seen.insert(child) {
                out.push(child);
                queue.push_back(child);
            }
        }
    }
    out
}

/// Socket inodes a process holds open.
fn socket_inodes(pid: u32) -> Vec<u64> {
    let Ok(fds) = std::fs::read_dir(Path::new("/proc").join(pid.to_string()).join("fd")) else {
        return Vec::new();
    };
    fds.flatten()
        .filter_map(|fd| std::fs::read_link(fd.path()).ok())
        .filter_map(|target| {
            let t = target.to_str()?;
            t.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()
        })
        .collect()
}

/// Listening sockets held by `root` or any process below it.
pub fn of_tree(root: u32) -> Vec<Listener> {
    let sockets = listening_sockets();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for pid in tree(root) {
        for inode in socket_inodes(pid) {
            if let Some(&(addr, port)) = sockets.get(&inode)
                && seen.insert((pid, inode))
            {
                out.push(Listener { pid, addr, port });
            }
        }
    }
    out
}

/// Exposed listeners of the tree that `expected` does not allow.
pub fn unexpected(root: u32, expected: &dyn Fn(&Listener) -> bool) -> Vec<Listener> {
    of_tree(root).into_iter().filter(|l| l.exposed() && !expected(l)).collect()
}

/// Stop the process holding an unexpected listener, only if it is still below
/// `root` (never `root` itself, never anything else on the machine).
pub fn stop(root: u32, listener: &Listener) -> bool {
    if listener.pid == root || !tree(root).contains(&listener.pid) {
        return false;
    }
    // SAFETY: plain signal to a process id that is a descendant of `root`.
    unsafe { libc::kill(listener.pid as i32, libc::SIGKILL) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    const TABLE4: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 111 1 0 100 0 0 10 0
   1: 00000000:20E4 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 222 1 0 100 0 0 10 0
   2: 0100007F:1F90 0100007F:D431 01 00000000:00000000 00:00000000 00000000  1000        0 333 1 0 100 0 0 10 0
   3: 0101A8C0:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 444 1 0 100 0 0 10 0
";
    const TABLE6: &str = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000000000000000000001000000:0050 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 555 1 0 100 0 0 10 0
   1: 00000000000000000000000000000000:0051 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 666 1 0 100 0 0 10 0
   2: 0000000000000000FFFF00000100007F:0052 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 777 1 0 100 0 0 10 0
";

    #[test]
    fn reads_listening_sockets_from_proc_tables() {
        let v4 = parse_table(TABLE4);
        assert_eq!(v4.len(), 3, "the established connection is not a listener");
        assert_eq!(v4[&111], ("127.0.0.1".parse().unwrap(), 8080));
        assert_eq!(v4[&222], ("0.0.0.0".parse().unwrap(), 8420));
        assert_eq!(v4[&444], ("192.168.1.1".parse().unwrap(), 22));
        let v6 = parse_table(TABLE6);
        assert_eq!(v6[&555], ("::1".parse().unwrap(), 80));
        assert_eq!(v6[&666], ("::".parse().unwrap(), 81));
        assert_eq!(v6[&777], ("::ffff:127.0.0.1".parse().unwrap(), 82));
    }

    #[test]
    fn only_loopback_counts_as_not_exposed() {
        let at = |a: &str| Listener { pid: 1, addr: a.parse().unwrap(), port: 1 };
        for a in ["127.0.0.1", "127.9.9.9", "::1", "::ffff:127.0.0.1"] {
            assert!(!at(a).exposed(), "{a}");
        }
        for a in ["0.0.0.0", "::", "192.168.1.5", "100.64.0.1", "::ffff:10.0.0.1", "fe80::1"] {
            assert!(at(a).exposed(), "{a}");
        }
    }

    #[test]
    fn parent_is_read_after_the_name() {
        assert_eq!(parent_of("42 (a) b) c) S 7 42 42 0"), Some(7));
        assert_eq!(parent_of("1 (systemd) S 0 1 1"), Some(0));
    }

    /// A throwaway listener in a child of this test process.
    fn child_listening(addr: &str) -> (std::process::Child, u16) {
        let mut child = Command::new("python3")
            .args(["-c", "import socket,sys,time\ns=socket.socket()\ns.bind((sys.argv[1],0))\ns.listen()\nprint(s.getsockname()[1],flush=True)\ntime.sleep(30)", addr])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        (child, line.trim().parse().unwrap())
    }

    #[test]
    fn finds_a_loopback_listener_of_a_child_and_leaves_it() {
        let me = std::process::id();
        let (mut child, port) = child_listening("127.0.0.1");
        let found = of_tree(me);
        let l = found.iter().find(|l| l.pid == child.id()).expect("child listener found");
        assert_eq!(l.port, port);
        assert!(!l.exposed());
        assert!(loopback_port_open(port));
        assert!(!unexpected(me, &|_| false).iter().any(|l| l.pid == child.id()));
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn stops_a_child_listening_on_all_addresses() {
        let me = std::process::id();
        let (mut child, port) = child_listening("0.0.0.0");
        let bad = unexpected(me, &|_| false);
        let l = bad.iter().find(|l| l.pid == child.id()).expect("exposed listener found").clone();
        assert_eq!(l.port, port);
        // An allowance (like the remote-access port) keeps it.
        assert!(!unexpected(me, &|x| x.port == port).iter().any(|x| x.pid == child.id()));
        // Never this process itself, never a process outside the tree.
        assert!(!stop(me, &Listener { pid: me, ..l.clone() }));
        assert!(!stop(child.id(), &Listener { pid: me, ..l.clone() }));
        assert!(stop(me, &l));
        let status = child.wait().unwrap();
        assert!(!status.success());
    }
}
