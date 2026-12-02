//! Whether you have confirmed that a target may be tested, and which hosts that covered.
//!
//! Without a confirmation, no command or request Phantom starts may name a host. With one, only the
//! hosts it covered. A confirmation is only ever written by `answer` (a click on the card), and stops
//! counting when the target, scope or authorisation of the challenge changes, or its date passes.
//!
//! Like `scope`, this reads the words of a command. It is not a firewall: a host built inside a
//! script, read from a file, written as a single word, or reached by a redirect the tool follows
//! on its own is not seen.

use crate::offline::FILE_TOOLS;
use crate::scope;
use crate::store::{Challenge, Store, now};
use crate::{Result, netguard};
use rusqlite::{OptionalExtension, params};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Record {
    /// `lab`, `client`, `contest` or `no`.
    pub answer: String,
    pub by: String,
    pub until: String,
    pub platform: String,
    fingerprint: String,
    /// The hosts that were confirmed, one per line.
    pub hosts: String,
    /// A host that turned up since and is waiting for your answer.
    pub drift: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    /// The challenge names no host.
    NoTarget,
    Needed,
    Declined,
    Expired,
    Verified,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::NoTarget => "no-target",
            State::Needed => "needed",
            State::Declined => "declined",
            State::Expired => "expired",
            State::Verified => "verified",
        }
    }
}

/// The hosts of the target and the scope list.
pub fn hosts(c: &Challenge) -> Vec<String> {
    let mut found = scope::rules(c);
    found.extend(scope::hosts_in(&c.target).unwrap_or_default());
    found.sort();
    found.dedup();
    found
}

fn fingerprint(c: &Challenge) -> String {
    [&c.target, &c.scope, &c.kind, &c.authorised_by, &c.authorised_until].map(String::as_str).join("\u{1f}")
}

pub fn record(store: &Store, challenge: i64) -> Result<Option<Record>> {
    Ok(store
        .db
        .query_row(
            "SELECT answer, by_whom, until, platform, fingerprint, hosts, drift FROM verifications WHERE challenge_id = ?1",
            [challenge],
            |r| {
                Ok(Record {
                    answer: r.get(0)?,
                    by: r.get(1)?,
                    until: r.get(2)?,
                    platform: r.get(3)?,
                    fingerprint: r.get(4)?,
                    hosts: r.get(5)?,
                    drift: r.get(6)?,
                })
            },
        )
        .optional()?)
}

fn save(store: &Store, challenge: i64, r: &Record) -> Result<()> {
    store.db.execute(
        "INSERT OR REPLACE INTO verifications
         (challenge_id, answer, by_whom, until, platform, fingerprint, hosts, drift, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![challenge, r.answer, r.by, r.until, r.platform, r.fingerprint, r.hosts, r.drift, now()],
    )?;
    Ok(())
}

/// The new host waiting for an answer, unless the challenge has changed since it turned up.
pub fn pending<'a>(c: &Challenge, r: &'a Record) -> &'a str {
    if r.fingerprint.is_empty() || r.fingerprint == fingerprint(c) { &r.drift } else { "" }
}

fn judge(c: &Challenge, r: Option<&Record>, today: &str) -> State {
    let current = r.filter(|r| r.fingerprint == fingerprint(c));
    match current.map(|r| r.answer.as_str()) {
        Some("no") => State::Declined,
        Some("client") if current.is_some_and(|r| r.until.as_str() < today) => State::Expired,
        Some("lab" | "client" | "contest") if current.is_some_and(|r| !r.hosts.is_empty()) => State::Verified,
        _ if hosts(c).is_empty() => State::NoTarget,
        _ => State::Needed,
    }
}

pub fn state(store: &Store, c: &Challenge, today: &str) -> Result<State> {
    Ok(judge(c, record(store, c.id)?.as_ref(), today))
}

fn real_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && matches!(text[5..7].parse::<u8>(), Ok(1..=12))
        && matches!(text[8..].parse::<u8>(), Ok(1..=31))
}

/// What you chose on the card.
pub struct Answer<'a> {
    pub answer: &'a str,
    pub by: &'a str,
    pub until: &'a str,
    pub platform: &'a str,
    pub isolated: bool,
}

/// Record your answer. A waiting new host joins the scope if you say yes to it.
pub fn answer(store: &Store, challenge: i64, a: &Answer, today: &str) -> Result<()> {
    let mut c = store.challenge_by_id(challenge)?;
    let old = record(store, challenge)?;
    // A question about a new host belongs to the target it came up under, not to an edited one.
    let drift = old.as_ref().map_or_else(String::new, |r| pending(&c, r).to_string());
    // "No" to a new host leaves what you had confirmed as it was.
    if a.answer == "no"
        && !drift.is_empty()
        && let Some(mut r) = old.clone()
    {
        r.drift.clear();
        save(store, challenge, &r)?;
        store.audit(challenge, "you", "refused new host", &drift)?;
        return Ok(());
    }
    let mut add: Vec<String> = Vec::new();
    if !drift.is_empty() {
        add.push(drift.clone());
    }
    let (mut by, mut until, mut platform) = ("", "", "");
    match a.answer {
        "no" => {}
        "lab" | "contest" => {
            if c.kind == "engagement" {
                return Err("this is client work: answer with who allowed it and until when".into());
            }
            if a.answer == "contest" {
                platform = a.platform.trim();
                if platform.is_empty() || !a.isolated {
                    return Err("name the challenge platform and confirm it is isolated for the contest".into());
                }
            }
        }
        "client" => {
            (by, until) = (a.by.trim(), a.until.trim());
            if by.is_empty() || !real_date(until) || until < today {
                return Err("say who allowed it and a date, today or later, that it lasts until".into());
            }
            // Client work is an engagement: it stays on this computer and its scope is explicit.
            add.extend(scope::hosts_in(&c.target).unwrap_or_default());
            c.kind = "engagement".into();
            c.authorised_by = by.into();
            c.authorised_until = until.into();
            if c.mode == "autonomous" {
                c.mode = "assisted".into();
            }
        }
        _ => return Err("choose one of the answers on the card".into()),
    }
    if a.answer != "no" {
        let known = scope::rules(&c);
        add.sort();
        add.dedup();
        for host in add.iter().filter(|h| !known.contains(h)) {
            if !c.scope.is_empty() && !c.scope.ends_with('\n') {
                c.scope.push('\n');
            }
            c.scope += host;
        }
    }
    let covered = hosts(&c);
    if a.answer != "no" && covered.is_empty() {
        return Err("there is no target to confirm: add one first".into());
    }
    store.update_challenge(&c)?;
    let r = Record {
        answer: a.answer.into(),
        by: by.into(),
        until: until.into(),
        platform: platform.into(),
        fingerprint: fingerprint(&c),
        hosts: if a.answer == "no" { String::new() } else { covered.join("\n") },
        drift: String::new(),
    };
    save(store, challenge, &r)?;
    let detail = format!("{}: {} {by} {until} {platform}", a.answer, covered.join(", "));
    store.audit(challenge, "you", "answered the target card", detail.trim())?;
    Ok(())
}

/// Remember a host that was not confirmed, so the card can ask about it. Internal addresses are
/// never offered this way: a hostile page must not be able to ask you to open your own network.
fn ask_about(store: &Store, c: &Challenge, host: &str) -> Result<()> {
    if netguard::parse_host(host).ok().is_none_or(|h| netguard::internal_host(&h).is_some()) {
        return Ok(());
    }
    let mut r = record(store, c.id)?.unwrap_or_default();
    // A record from before the target was edited counts for nothing: drop it.
    if !r.fingerprint.is_empty() && r.fingerprint != fingerprint(c) {
        r = Record::default();
    }
    if r.drift != host {
        r.drift = host.into();
        save(store, c.id, &r)?;
        store.audit(c.id, "phantom", "new host, asking again", host)?;
    }
    Ok(())
}

/// `10.0.0.0/24`, `10.0.0.1-254`, `10.0.0.*`: more than one address in one word.
fn is_range(word: &str) -> bool {
    let value = word.rsplit('=').next().unwrap_or(word);
    let parts: Vec<&str> = value.splitn(4, '.').collect();
    let [a, b, c, last] = parts[..] else { return false };
    let octet = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit() || b"-,*".contains(&b));
    if !(octet(a) && octet(b) && octet(c)) {
        return false;
    }
    let (host, mask) = last.split_once('/').map_or((last, None), |(h, m)| (h, Some(m)));
    if !octet(host) {
        return false;
    }
    [a, b, c, host].iter().any(|p| p.contains(['-', ',', '*'])) || mask.is_some_and(|m| m.parse::<u8>().is_ok_and(|m| m < 32))
}

/// Programs that go where a word tells them, even if a file of that name exists.
const REACHING: &[&str] = &["curl", "wget", "nc", "ncat", "netcat", "socat", "nmap", "ssh", "scp", "sftp", "telnet",
    "ftp", "ffuf", "gobuster", "feroxbuster", "dirb", "wfuzz", "nikto", "whatweb", "nuclei", "httpx", "sqlmap", "dig",
    "whois", "host", "nslookup", "ping", "traceroute"];

/// May these words (program first) be run or requested? `folder` is where the command runs:
/// a word that names a file there is a file, not a host.
pub fn check(store: &Store, c: &Challenge, words: &[&str], folder: Option<&Path>, today: &str) -> std::result::Result<(), String> {
    let program = words.first().map_or("", |p| p.rsplit('/').next().unwrap_or(p));
    // Programs that only read files cannot reach anything.
    if FILE_TOOLS.contains(&program) {
        return Ok(());
    }
    let rec = record(store, c.id).map_err(|e| e.to_string())?;
    let now = judge(c, rec.as_ref(), today);
    let covered: Vec<String> =
        rec.as_ref().map_or_else(Vec::new, |r| r.hosts.lines().map(str::to_string).collect());
    let mut named = Vec::new();
    for word in words {
        // A file in the challenge folder is not a host, but an archive can plant a file named like one,
        // so this never applies to an address, a URL or a program that connects to what it is given.
        let plain = !word.is_empty()
            && !word.starts_with(['/', '-'])
            && !word.contains("://")
            && word.parse::<std::net::IpAddr>().is_err()
            && !REACHING.contains(&program);
        if plain && folder.is_some_and(|f| f.join(word).is_file()) {
            continue;
        }
        if is_range(word) && !(now == State::Verified && covered.iter().any(|r| r == word)) {
            return Err(format!("`{word}` covers a range of addresses you have not confirmed"));
        }
        named.extend(scope::hosts_in(word)?);
    }
    if program == "nmap" && words.iter().any(|w| w.starts_with("-iL") || w.starts_with("-iR")) {
        return Err("targets read from a file or picked at random cannot be checked".into());
    }
    if named.is_empty() {
        return Ok(());
    }
    match now {
        State::Needed => Err("the target is not confirmed yet: answer the card in the chat first".into()),
        State::Declined => Err("you answered that you may not test this target".into()),
        State::Expired => Err("the permission for this target has run out: answer the card again".into()),
        State::NoTarget => {
            ask_about(store, c, &named[0]).map_err(|e| e.to_string())?;
            Err(format!("`{}` has not been confirmed: answer the card in the chat first", named[0]))
        }
        State::Verified => {
            for host in &named {
                if !scope::allowed(host, &covered) {
                    ask_about(store, c, host).map_err(|e| e.to_string())?;
                    return Err(format!("`{host}` is not what you confirmed: confirm the new address first"));
                }
            }
            Ok(())
        }
    }
}

/// Look in a tool's output for a redirect to a host you have not confirmed.
pub fn watch_output(store: &Store, c: &Challenge, output: &str, today: &str) -> Result<()> {
    if state(store, c, today)? != State::Verified {
        return Ok(());
    }
    let covered: Vec<String> = record(store, c.id)?.map_or_else(Vec::new, |r| r.hosts.lines().map(str::to_string).collect());
    for line in output.lines() {
        let Some((name, value)) = line.trim().split_once(':') else { continue };
        let value = value.trim();
        if !name.eq_ignore_ascii_case("location") || !value.contains("//") {
            continue;
        }
        for host in scope::hosts_in(value).unwrap_or_default() {
            if !scope::allowed(&host, &covered) {
                return ask_about(store, c, &host);
            }
        }
    }
    Ok(())
}

/// What the model is told about the target.
pub fn brief(store: &Store, c: &Challenge, today: &str) -> Result<String> {
    Ok(match state(store, c, today)? {
        State::Verified => {
            let hosts = record(store, c.id)?.map_or_else(String::new, |r| r.hosts.replace('\n', ", "));
            let mut text = format!(
                "\nThe student has confirmed they may test: {hosts}. You may propose any installed Kali tool that \
                 runs without root, not only the ones listed, on those hosts and no others. The student still \
                 approves every command.\n"
            );
            // Client work keeps the stricter rule.
            if c.kind == "ctf" {
                text += "This is a confirmed CTF target: when the evidence calls for it you may also propose password \
                         guessing against these hosts, or commands that change or delete data. The student must type \
                         `confirmed` for each. Denial of service stays forbidden.\n";
            }
            text
        }
        State::NoTarget => String::new(),
        _ => "\nThe student has not confirmed that this target may be tested. Explain in words only and propose \
              no command that touches it. Showing the target page in the Browser (an ```open block) is allowed when \
              the student asks: that is the student looking at a page, not a test by you.\n"
            .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: &str = "2026-06-15";

    fn said(answer: &'static str) -> Answer<'static> {
        Answer { answer, by: "", until: "", platform: "", isolated: false }
    }

    fn setup() -> (Store, Challenge) {
        let s = Store::in_memory().unwrap();
        let mut c = s.save_challenge("a", "web", "").unwrap();
        c.target = "http://shop.test/".into();
        s.update_challenge(&c).unwrap();
        (s, c)
    }

    fn run(s: &Store, id: i64, words: &[&str]) -> std::result::Result<(), String> {
        check(s, &s.challenge_by_id(id).unwrap(), words, None, TODAY)
    }

    #[test]
    fn nothing_touches_a_target_before_you_confirm_it() {
        let (s, c) = setup();
        assert_eq!(state(&s, &c, TODAY).unwrap(), State::Needed);
        assert!(run(&s, c.id, &["curl", "http://shop.test/"]).is_err());
        assert!(run(&s, c.id, &["strings", "dump.bin"]).is_ok());
        assert!(run(&s, c.id, &["echo", "hello"]).is_ok());
        answer(&s, c.id, &said("no"), TODAY).unwrap();
        assert!(run(&s, c.id, &["curl", "http://shop.test/"]).unwrap_err().contains("may not test"));
        assert!(!brief(&s, &c, TODAY).unwrap().contains("password"));
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(brief(&s, &s.challenge_by_id(c.id).unwrap(), TODAY).unwrap().contains("password"));
        assert!(run(&s, c.id, &["whatweb", "http://shop.test/"]).is_ok());
        assert!(run(&s, c.id, &["nuclei", "-u", "shop.test"]).is_ok());
    }

    #[test]
    fn a_new_host_asks_again_and_a_changed_target_voids_the_answer() {
        let (s, c) = setup();
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(run(&s, c.id, &["curl", "http://other.example/"]).is_err());
        assert_eq!(record(&s, c.id).unwrap().unwrap().drift, "other.example");
        // Saying no keeps the first confirmation.
        answer(&s, c.id, &said("no"), TODAY).unwrap();
        assert!(run(&s, c.id, &["curl", "http://shop.test/"]).is_ok());
        assert!(run(&s, c.id, &["curl", "http://other.example/"]).is_err());
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(run(&s, c.id, &["curl", "http://other.example/"]).is_ok());
        let mut changed = s.challenge_by_id(c.id).unwrap();
        changed.scope += "\nthird.example";
        s.update_challenge(&changed).unwrap();
        assert_eq!(state(&s, &changed, TODAY).unwrap(), State::Needed);
        assert!(run(&s, c.id, &["curl", "http://shop.test/"]).is_err());
    }

    #[test]
    fn client_work_needs_a_name_and_a_date_that_has_not_passed() {
        let (s, c) = setup();
        let client = |by, until| Answer { answer: "client", by, until, platform: "", isolated: false };
        for (by, until) in [("", "2026-07-01"), ("Lead", ""), ("Lead", "2026-06-14"), ("Lead", "next week!")] {
            assert!(answer(&s, c.id, &client(by, until), TODAY).is_err(), "{by} {until}");
        }
        answer(&s, c.id, &client("Lead", "2026-06-15"), TODAY).unwrap();
        let now = s.challenge_by_id(c.id).unwrap();
        assert_eq!((now.kind.as_str(), now.scope.as_str()), ("engagement", "shop.test"));
        assert!(!brief(&s, &now, TODAY).unwrap().contains("password"), "client work keeps the stricter rule");
        assert_eq!(state(&s, &now, TODAY).unwrap(), State::Verified);
        assert_eq!(state(&s, &now, "2026-06-16").unwrap(), State::Expired);
        assert!(answer(&s, c.id, &said("lab"), TODAY).is_err(), "an engagement is never turned back into a lab");
    }

    #[test]
    fn a_contest_box_needs_its_platform_and_isolation() {
        let (s, c) = setup();
        let contest = |platform, isolated| Answer { answer: "contest", by: "", until: "", platform, isolated };
        assert!(answer(&s, c.id, &contest("", true), TODAY).is_err());
        assert!(answer(&s, c.id, &contest("CyStar", false), TODAY).is_err());
        answer(&s, c.id, &contest("CyStar", true), TODAY).unwrap();
    }

    #[test]
    fn ranges_files_of_targets_and_internal_addresses_are_not_waved_through() {
        let (s, mut c) = setup();
        c.target = "http://93.184.216.34/".into();
        s.update_challenge(&c).unwrap();
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(run(&s, c.id, &["nmap", "93.184.216.34"]).is_ok());
        assert!(run(&s, c.id, &["nmap", "93.184.216.34/32"]).is_ok());
        for bad in ["93.184.216.34/24", "93.184.216.1-254", "93.184.216.*", "93.184.1,2.34"] {
            assert!(run(&s, c.id, &["nmap", bad]).is_err(), "{bad}");
        }
        assert!(run(&s, c.id, &["nmap", "-iL", "hosts.txt"]).is_err());
        assert!(run(&s, c.id, &["curl", "http://169.254.169.254/"]).is_err());
        assert_eq!(record(&s, c.id).unwrap().unwrap().drift, "");
    }

    #[test]
    fn a_file_named_like_a_host_hides_nothing_from_a_tool_that_connects() {
        let (s, c) = setup();
        let folder = std::env::temp_dir().join(format!("deck-planted-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["attacker.example", "notes.vmdk"] {
            std::fs::write(folder.join(name), "x").unwrap();
        }
        assert!(check(&s, &c, &["curl", "attacker.example"], Some(&folder), TODAY).is_err());
        assert!(check(&s, &c, &["r2", "notes.vmdk"], Some(&folder), TODAY).is_ok());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_old_question_does_not_follow_an_edited_target() {
        let (s, c) = setup();
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(run(&s, c.id, &["curl", "http://stale.example/"]).is_err());
        let mut edited = s.challenge_by_id(c.id).unwrap();
        edited.target = "http://new.test/".into();
        s.update_challenge(&edited).unwrap();
        assert_eq!(pending(&edited, &record(&s, c.id).unwrap().unwrap()), "");
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        assert!(!s.challenge_by_id(c.id).unwrap().scope.contains("stale.example"));
    }

    #[test]
    fn a_redirect_seen_in_output_asks_again() {
        let (s, c) = setup();
        answer(&s, c.id, &said("lab"), TODAY).unwrap();
        let c = s.challenge_by_id(c.id).unwrap();
        watch_output(&s, &c, "HTTP/1.1 302\nLocation: /login\nLocation: http://shop.test/a\n", TODAY).unwrap();
        assert_eq!(record(&s, c.id).unwrap().unwrap().drift, "");
        watch_output(&s, &c, "HTTP/1.1 302\r\nlocation: https://elsewhere.example/x\r\n", TODAY).unwrap();
        assert_eq!(record(&s, c.id).unwrap().unwrap().drift, "elsewhere.example");
    }
}
