//! Offline sandbox: tools that need no network run without one.
//!
//! The program runs in a new network namespace that has only a loopback interface of its own, so it
//! reaches nothing, not even this machine's local services. Files and everything else are unchanged
//! (the stricter `sandbox` hides files too). Tried in order: `unshare --map-current-user --net` (keeps
//! your user id, so tools that refuse to run as root still work), `unshare -rn`, `bwrap --unshare-net`.
//! With none of them working the tool runs as before and its command line says so.

use crate::store::Challenge;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// Tools that read files and never need the network.
pub(crate) const FILE_TOOLS: &[&str] = &[
    "file", "strings", "exiftool", "binwalk", "foremost", "mmls", "fls", "icat", "fsstat", "bulk_extractor",
    "objdump", "readelf", "nm", "xxd", "hexdump", "od", "steghide", "stegseek", "zsteg", "pngcheck",
    "checksec", "capinfos", "ROPgadget", "john", "hashcat", "hashid", "jq", "base64", "sha256sum", "md5sum",
    "sha1sum", "unzip", "7z", "tar", "gzip", "zcat", "zbarimg", "identify", "pdfinfo", "pdftotext", "qpdf",
];

/// Programs that may need the network (or a local service) even with no target: they always keep it.
const NETWORKED: &[&str] = &[
    "python", "python3", "perl", "ruby", "node", "php", "java", "sage", "bash", "sh", "zsh", "dash",
    "curl", "wget", "nc", "ncat", "netcat", "socat", "nmap", "ssh", "scp", "sftp", "telnet", "ftp", "sqlmap",
    "ffuf", "gobuster", "nikto", "whatweb", "hydra", "dig", "whois", "host", "nslookup", "ping", "tcpdump",
    "tshark", "wireshark", "openssl", "recon-ng", "sherlock", "theHarvester", "msfconsole", "git", "pip",
    "pip3", "apt", "gdb", "burpsuite", "vol", "r2", "radare2", "rea", "ltrace", "strace", "env", "timeout",
    "nice", "nohup", "stdbuf", "xargs", "make", "parallel", "busybox", "watch", "time", "sudo", "setsid",
];

/// Whether this command should run offline: a file-analysis tool, or a CTF challenge with no target or
/// scope whose command names no host and is not an interpreter, a network tool or a program of its own.
pub fn wanted(challenge: &Challenge, program: &str, args: &[String]) -> bool {
    if program.contains('/') {
        return false;
    }
    let words: Vec<&str> = std::iter::once(program).chain(args.iter().map(String::as_str)).collect();
    if crate::scope::names_a_host(&words) {
        return false;
    }
    FILE_TOOLS.contains(&program)
        || (challenge.kind == "ctf" && crate::scope::rules(challenge).is_empty() && !NETWORKED.contains(&program))
}

const CANDIDATES: &[&[&str]] = &[
    &["unshare", "--map-current-user", "--net", "--"],
    &["unshare", "-rn", "--"],
    &["bwrap", "--unshare-net", "--dev-bind", "/", "/", "--die-with-parent", "--"],
];

fn works(prefix: &[&str]) -> bool {
    Command::new(prefix[0])
        .args(&prefix[1..])
        .arg("true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The words to put before a program to run it with no network, or `None` when nothing here can.
/// Found once per run of Phantom.
pub fn prefix() -> Option<&'static [String]> {
    static FOUND: OnceLock<Option<Vec<String>>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            CANDIDATES.iter().find(|c| works(c)).map(|c| c.iter().map(|w| w.to_string()).collect())
        })
        .as_deref()
}

/// What to show before the command line of a run that wanted to be offline.
pub const LABEL: &str = "[offline]";
pub const WARNING: &str = "[network on: no offline sandbox works here (unshare, bwrap)]";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn decides_which_tools_go_offline() {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "forensics", "").unwrap();
        let a = |v: &[&str]| v.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert!(wanted(&c, "strings", &a(&["dump.bin"])));
        assert!(wanted(&c, "grep", &a(&["-r", "flag", "."])), "no target: an ordinary program goes offline");
        assert!(!wanted(&c, "python3", &a(&["solve.py"])), "an exploit script may need its remote");
        assert!(!wanted(&c, "./chall", &[]));
        assert!(!wanted(&c, "nc", &a(&["chal.example", "1337"])));
        c.target = "http://box.test/".into();
        assert!(wanted(&c, "binwalk", &a(&["-e", "fw.bin"])));
        assert!(!wanted(&c, "grep", &a(&["x", "y"])), "with a target, only file tools go offline");
        assert!(!wanted(&c, "file", &a(&["http://box.test/x"])), "a command naming a host keeps the network");
    }

    #[test]
    fn a_tool_offline_cannot_reach_even_this_machine() {
        let Some(prefix) = prefix() else {
            eprintln!("no offline sandbox works here; skipped");
            return;
        };
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let connect = format!("exec 3<>/dev/tcp/127.0.0.1/{port}");
        let plain = Command::new("bash").args(["-c", &connect]).stderr(Stdio::null()).status().unwrap();
        assert!(plain.success(), "the listener is reachable without the sandbox");
        let offline = Command::new(&prefix[0])
            .args(&prefix[1..])
            .args(["bash", "-c", &connect])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!offline.success(), "{prefix:?} still reached 127.0.0.1:{port}");
        // The user id is kept with the first method, so tools that refuse root still run.
        if prefix.iter().any(|w| w == "--map-current-user") {
            let out = Command::new(&prefix[0]).args(&prefix[1..]).args(["id", "-u"]).output().unwrap();
            let outside = Command::new("id").arg("-u").output().unwrap();
            assert_eq!(out.stdout, outside.stdout);
        }
    }
}
