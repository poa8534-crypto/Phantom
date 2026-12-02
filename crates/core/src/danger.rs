//! Which suggested commands need the word `confirmed` typed, every time: password guessing against a
//! live login, denial of service, and destructive commands.
//!
//! This is a list of known tools and options, not a proof that anything else is harmless: a tool or
//! option that is not named here is not stopped. Reading the command is still the real check.

const GUESSING: &str = "This guesses passwords against a live login.";
const FLOODING: &str = "This can deny service: it floods or exhausts the target.";
const DESTROYS: &str = "This can delete or change data, or disrupt a system.";
const UNREADABLE: &str = "This runs code or a shell that Phantom cannot check.";
const SCRIPT: &str = "This script reaches a network, starts programs or removes files.";

fn base(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// A program that is dangerous whatever its arguments.
fn by_name(name: &str) -> Option<&'static str> {
    match name {
        "hydra" | "xhydra" | "medusa" | "ncrack" | "patator" | "crowbar" | "brutespray" | "kerbrute" => Some(GUESSING),
        "hping3" | "slowhttptest" | "slowloris" | "t50" | "goldeneye" | "mdk3" | "mdk4" | "aireplay-ng" | "siege"
        | "ab" | "wrk" | "vegeta" | "yersinia" => Some(FLOODING),
        "rm" | "dd" | "shred" | "wipefs" | "fdisk" | "parted" | "truncate" | "kill" | "pkill" | "killall"
        | "shutdown" | "reboot" | "halt" | "poweroff" | "mv" | "msfconsole" => Some(DESTROYS),
        _ if name == "mkfs" || name.starts_with("mkfs.") => Some(DESTROYS),
        _ => None,
    }
}

fn by_options(name: &str, args: &[String]) -> Option<&'static str> {
    let any = |test: &dyn Fn(&str) -> bool| args.iter().any(|a| test(a));
    let starts = |options: &[&str]| args.iter().any(|a| options.iter().any(|o| a.starts_with(o)));
    let value_of = |options: &[&str]| -> Vec<String> {
        let mut values = Vec::new();
        for (i, a) in args.iter().enumerate() {
            for o in options {
                if a == o {
                    values.extend(args.get(i + 1).map(|v| v.to_ascii_lowercase()));
                } else if let Some(rest) = a.strip_prefix(o) {
                    values.push(rest.trim_start_matches('=').to_ascii_lowercase());
                }
            }
        }
        values
    };
    match name {
        "nxc" | "netexec" | "crackmapexec" | "cme" => starts(&["-p", "-H", "--password", "--hash"]).then_some(GUESSING),
        "wpscan" => starts(&["-P", "--passwords", "--password-attack"]).then_some(GUESSING),
        "ffuf" | "wfuzz" | "gobuster" => {
            let joined = args.join(" ").to_ascii_lowercase();
            (joined.contains("fuzz") && ["passw", "pwd=", "passwd"].iter().any(|w| joined.contains(w))).then_some(GUESSING)
        }
        "nmap" => {
            let scripts = value_of(&["--script"]).join(",");
            if scripts.contains("brute") {
                Some(GUESSING)
            } else if scripts.contains("dos") {
                Some(FLOODING)
            } else {
                ["exploit", "intrusive", "all", "*"].iter().any(|w| scripts.contains(w)).then_some(DESTROYS)
            }
        }
        "nuclei" => {
            let picked = value_of(&["-tags", "-itags", "-t", "-id"]).join(",");
            if ["brute", "default-login"].iter().any(|w| picked.contains(w)) {
                Some(GUESSING)
            } else {
                picked.split([',', '/']).any(|w| w == "dos").then_some(FLOODING)
            }
        }
        "ping" => any(&|a| a.starts_with('-') && !a.starts_with("--") && a.contains('f')).then_some(FLOODING),
        "curl" => {
            let changes = value_of(&["-X", "--request"]).iter().any(|m| matches!(m.as_str(), "delete" | "put" | "patch"));
            (changes || starts(&["-T", "--upload-file"])).then_some(DESTROYS)
        }
        "sqlmap" => {
            let risky = value_of(&["--risk"]).iter().any(|v| v != "1");
            (risky || starts(&["--os-", "--file-write", "--file-dest", "--sql-shell", "--sql-query", "--sql-file", "--purge", "--reg-"]))
                .then_some(DESTROYS)
        }
        "find" => any(&|a| a == "-delete" || a.starts_with("-exec") || a.starts_with("-ok")).then_some(DESTROYS),
        "chmod" | "chown" | "chgrp" => {
            any(&|a| a == "--recursive" || (a.starts_with('-') && !a.starts_with("--") && a.contains('R'))).then_some(DESTROYS)
        }
        _ => None,
    }
}

/// Words in a script that mean it reaches a network, starts programs or removes files.
const SCRIPT_MARKS: &[&str] = &["socket", "requests", "urllib", "http.client", "httpx", "aiohttp", "pwn", "paramiko",
    "ftplib", "smtplib", "telnetlib", "scapy", "subprocess", "os.system", "os.popen", "os.exec", "os.spawn", "rmtree",
    "os.remove", "unlink", "rmdir", "ctypes", "__import__", "importlib", "eval(", "exec("];

fn marked(code: &str) -> bool {
    SCRIPT_MARKS.iter().any(|m| code.contains(m))
}

/// Why this command needs `confirmed` typed, or `None`.
pub fn reason(program: &str, args: &[String], script: &str) -> Option<&'static str> {
    // A script Phantom wrote is shown in full, so it is judged by what it says.
    if !script.is_empty() {
        return marked(script).then_some(SCRIPT);
    }
    let name = base(program);
    if let Some(why) = by_name(name).or_else(|| by_options(name, args)) {
        return Some(why);
    }
    if matches!(name, "sh" | "bash" | "zsh" | "dash" | "ssh" | "awk" | "gawk") {
        return Some(UNREADABLE);
    }
    // Programs that start another one: judge every later word as if it were that program.
    if matches!(name, "env" | "nice" | "nohup" | "timeout" | "setsid" | "stdbuf" | "xargs" | "time" | "watch"
        | "parallel" | "busybox" | "proxychains" | "proxychains4" | "torsocks" | "unshare" | "script" | "flock")
    {
        for (i, word) in args.iter().enumerate() {
            if let Some(why) = reason(word, &args[i + 1..], "") {
                return Some(why);
            }
            if word.contains(char::is_whitespace) {
                return Some(UNREADABLE);
            }
        }
        return None;
    }
    let interpreter = name.starts_with("python") || matches!(name, "perl" | "ruby" | "node" | "php" | "lua");
    if interpreter && !args.iter().all(|a| matches!(a.as_str(), "--version" | "-V" | "-h" | "--help")) {
        let inline = args.iter().position(|a| matches!(a.as_str(), "-c" | "-e" | "-r"));
        return match inline.and_then(|i| args.get(i + 1)) {
            Some(code) => marked(code).then_some(UNREADABLE),
            None => Some(UNREADABLE),
        };
    }
    None
}

/// Like `reason`, for how it will run. Isolated (no network, only the challenge folder), code and shells
/// that merely cannot be checked need no word. A known guessing, flooding or destructive command still does.
pub fn needed(program: &str, args: &[String], script: &str, isolated: bool) -> Option<&'static str> {
    reason(program, args, script).filter(|&why| !(isolated && (why == UNREADABLE || why == SCRIPT)))
}

/// The typed word. Nothing else counts.
pub fn confirmed(typed: &str) -> bool {
    typed.trim().eq_ignore_ascii_case("confirmed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(line: &str) -> Option<&'static str> {
        let mut words = shell_words::split(line).unwrap();
        let program = words.remove(0);
        reason(&program, &words, "")
    }

    #[test]
    fn guessing_flooding_and_destroying_need_the_word() {
        for line in ["hydra -l a -P p h ssh", "/usr/bin/hydra h ssh", "timeout 30 hydra h ssh", "env A=1 medusa -h h",
            "proxychains4 -q ncrack h", "nxc smb h -u a -p b", "wpscan --url http://h -P list",
            "ffuf -u http://h/login -d 'user=a&password=FUZZ' -w l", "nmap --script ssh-brute h",
            "nmap --script=http-slowloris-check,dos h", "hping3 --flood h", "ping -f h", "slowhttptest -u http://h",
            "curl -X DELETE http://h/1", "nuclei -u h -tags dos", "nuclei -u h -t http/default-logins/", "curl -XPUT http://h/1", "curl -T f http://h/", "sqlmap -u http://h --os-shell",
            "sqlmap -u http://h --risk=3", "rm -rf x", "timeout 5 rm x", "find . -delete", "bash -c 'hydra h ssh'",
            "sh run.sh", "python3 exploit.py", "python3 -c 'import socket'", "msfconsole -q"] {
            assert!(why(line).is_some(), "{line}");
        }
    }

    #[test]
    fn ordinary_checks_do_not() {
        for line in ["curl -sS -i http://h/", "curl -X POST -d a=1 http://h/", "nmap -sV -p 80 h", "nmap --script http-title h",
            "whatweb http://h", "nuclei -u http://h", "ffuf -u http://h/FUZZ -w common.txt", "gobuster dir -u http://h -w l",
            "sqlmap -u 'http://h/?id=1' --batch", "john --wordlist=w hashes", "hashcat -m 0 h w", "strings -n 8 f",
            "timeout 30 nmap h", "python3 --version", "python3 -c 'print(1)'", "ping -c 1 h", "nikto -h http://h"] {
            assert_eq!(why(line), None, "{line}");
        }
    }

    #[test]
    fn isolated_code_needs_no_word_but_a_destructive_command_still_does() {
        let needs = |line: &str| {
            let mut words = shell_words::split(line).unwrap();
            let program = words.remove(0);
            needed(&program, &words, "", true).is_some()
        };
        for line in ["python3 solve.py", "bash x.sh", "awk -f a b", "timeout 5 python3 solve.py"] {
            assert!(!needs(line), "{line}");
        }
        for line in ["rm -rf x", "timeout 5 rm x", "hydra h ssh", "find . -delete", "mv a b"] {
            assert!(needs(line), "{line}");
        }
        assert_eq!(needed("python3", &["s.py".into()], "import requests", true), None);
        assert!(needed("python3", &["s.py".into()], "import requests", false).is_some());
    }

    #[test]
    fn a_shown_script_is_judged_by_what_it_says() {
        let a = vec!["step-1.py".to_string()];
        assert_eq!(reason("python3", &a, "print(bytes([1^2]))"), None);
        assert!(reason("python3", &a, "import requests").is_some());
        assert!(reason("python3", &a, "import shutil; shutil.rmtree('x')").is_some());
        assert!(confirmed(" Confirmed ") && !confirmed("yes") && !confirmed("") && !confirmed("confirm"));
    }
}
