//! The tools each competition category needs, and whether they are installed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::process::{Command, Stdio};

pub struct Need {
    /// Program name, or `py:module` for a Python module.
    pub name: &'static str,
    /// Kali package that provides it; empty when apt does not.
    pub package: &'static str,
}

const fn need(name: &'static str, package: &'static str) -> Need {
    Need { name, package }
}

pub struct Kit {
    pub category: &'static str,
    pub tools: &'static [Need],
}

/// Tools by category. "auth" is a tag on web challenges.
pub const KITS: &[Kit] = &[
    Kit { category: "web", tools: &[
        need("curl", "curl"), need("ffuf", "ffuf"), need("gobuster", "gobuster"),
        need("sqlmap", "sqlmap"), need("whatweb", "whatweb"), need("nikto", "nikto"),
        need("burpsuite", "burpsuite"), need("john", "john"), need("hydra", "hydra"),
        need("hashcat", "hashcat"), need("py:jwt", "python3-jwt"),
    ] },
    Kit { category: "pwn", tools: &[
        need("gdb", "gdb"), need("checksec", "checksec"), need("py:pwn", "python3-pwntools"),
        need("ROPgadget", "python3-ropgadget"), need("objdump", "binutils"), need("nc", "netcat-traditional"),
    ] },
    Kit { category: "reverse", tools: &[
        need("rea", ""), need("r2", "radare2"), need("objdump", "binutils"), need("strings", "binutils"),
        need("gdb", "gdb"), need("ltrace", "ltrace"), need("strace", "strace"),
    ] },
    Kit { category: "crypto", tools: &[
        need("openssl", "openssl"), need("hashid", "hashid"), need("john", "john"),
        need("hashcat", "hashcat"), need("py:Cryptodome", "python3-pycryptodome"),
        need("py:gmpy2", "python3-gmpy2"), need("py:sympy", "python3-sympy"), need("py:z3", "python3-z3"),
    ] },
    Kit { category: "forensics", tools: &[
        need("file", "file"), need("exiftool", "libimage-exiftool-perl"), need("binwalk", "binwalk"),
        need("foremost", "foremost"), need("mmls", "sleuthkit"), need("bulk_extractor", "bulk-extractor"),
        need("autopsy", "autopsy"), need("vol", ""),
    ] },
    Kit { category: "network", tools: &[
        need("tshark", "tshark"), need("wireshark", "wireshark"), need("capinfos", "wireshark-common"),
        need("nmap", "nmap"), need("tcpdump", "tcpdump"), need("py:scapy", "python3-scapy"),
    ] },
    Kit { category: "osint", tools: &[
        need("recon-ng", "recon-ng"), need("sherlock", "sherlock"), need("theHarvester", "theharvester"),
        need("whois", "whois"), need("dig", "bind9-dnsutils"),
    ] },
    Kit { category: "stego", tools: &[
        need("steghide", "steghide"), need("stegseek", "stegseek"), need("zsteg", ""),
        need("binwalk", "binwalk"), need("exiftool", "libimage-exiftool-perl"), need("py:PIL", "python3-pil"),
    ] },
    Kit { category: "misc", tools: &[need("python3", "python3"), need("jq", "jq"), need("xxd", "xxd")] },
];

/// `(tool, why it helps, how to call it)`. Shown to you and to the model.
pub const GUIDES: &[(&str, &str, &str)] = &[
    ("file", "Says what a file really is, whatever its name.", "file FILE"),
    ("strings", "Pulls readable text out of any file.", "strings -n 8 FILE  (add -el for UTF-16)"),
    ("exiftool", "Reads hidden metadata.", "exiftool FILE"),
    ("binwalk", "Finds files packed inside files.", "binwalk FILE ; binwalk -e FILE extracts"),
    ("checksec", "Shows which binary protections are on.", "checksec --file=FILE"),
    ("objdump", "Disassembles and lists headers.", "objdump -d -Mintel FILE ; objdump -T FILE"),
    ("r2", "Interactive disassembler.", "r2 -q -c 'aaa; afl' FILE"),
    ("rea", "Decompiles functions with Ghidra.", "rea decompile ./FILE main --filter-output normalized_result"),
    ("gdb", "Watches a program run.", "interactive: use the terminal tab"),
    ("ltrace", "Shows library calls, such as password compares.", "ltrace ./FILE ARGS  (runs the program: isolate it)"),
    ("tshark", "Reads packet captures.", "tshark -r FILE -q -z io,phs ; tshark -r FILE -Y http.request"),
    ("capinfos", "Summarises a capture file.", "capinfos FILE"),
    ("nmap", "Finds open ports on hosts in scope.", "nmap -sV -p- HOST"),
    ("curl", "Sends HTTP requests.", "curl -sS -i URL"),
    ("ffuf", "Finds hidden paths.", "ffuf -u URL/FUZZ -w WORDLIST"),
    ("sqlmap", "Tests for SQL injection.", "sqlmap -u 'URL?id=1' --batch"),
    ("hashid", "Guesses the kind of hash.", "hashid HASH"),
    ("john", "Cracks hashes offline.", "john --wordlist=WORDLIST HASHFILE"),
    ("openssl", "Inspects keys and does standard crypto.", "openssl rsa -pubin -in key.pem -text -noout"),
    ("steghide", "Extracts data hidden in JPEG and WAV.", "steghide extract -sf FILE -p PASSWORD"),
    ("zsteg", "Finds data hidden in PNG and BMP.", "zsteg FILE"),
    ("mmls", "Lists partitions of a disk image.", "mmls IMAGE"),
    ("whois", "Shows who registered a domain.", "whois DOMAIN"),
];

/// The longer guide for one tool, from `docs/tools/<tool>.md` in the project.
/// Only names listed in `GUIDES` are read, so a model cannot name another file.
pub fn guide(project: &std::path::Path, name: &str) -> Option<String> {
    use std::io::Read;
    let (tool, ..) = GUIDES.iter().find(|(tool, ..)| *tool == name)?;
    let file = std::fs::File::open(project.join(format!("docs/tools/{tool}.md"))).ok()?;
    let mut text = String::new();
    file.take(MAX_GUIDE).read_to_string(&mut text).ok()?;
    Some(text)
}

/// Guides are meant to stay near 2 KB.
const MAX_GUIDE: u64 = 4 * 1024;

/// Full path of an executable on `PATH`.
pub fn which(program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let usable = |p: &PathBuf| {
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(usable);
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(program)).find(usable)
}

/// Checking a Python module starts Python, so each answer is kept for a minute.
pub fn installed(need: &Need) -> bool {
    static KNOWN: Mutex<BTreeMap<&str, (Instant, bool)>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, yes)) = known.get(need.name)
        && when.elapsed() < Duration::from_secs(60)
    {
        return *yes;
    }
    let yes = look_for(need);
    known.insert(need.name, (Instant::now(), yes));
    yes
}

fn look_for(need: &Need) -> bool {
    match need.name.strip_prefix("py:") {
        // `-I` keeps the current folder, possibly a challenge folder, off the import path.
        Some(module) => Command::new("python3")
            .args(["-I", "-c", "import importlib.util,sys; sys.exit(importlib.util.find_spec(sys.argv[1]) is None)", module])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success()),
        None => which(need.name).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_tool_has_a_guide_and_nothing_else_is_read() {
        let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (tool, ..) in GUIDES {
            let size = std::fs::metadata(project.join(format!("docs/tools/{tool}.md"))).map(|m| m.len());
            assert!(size.is_ok_and(|n| n > 0 && n <= MAX_GUIDE), "guide for {tool}");
            assert!(guide(&project, tool).is_some_and(|g| g.starts_with('#')), "{tool}");
        }
        for name in ["README", "../HANDOFF", "no-such-tool", ""] {
            assert_eq!(guide(&project, name), None, "{name}");
        }
    }
}
