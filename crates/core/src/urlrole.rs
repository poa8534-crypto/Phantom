//! What a web address in a challenge is for: the site to attack, or a page that holds the task.
//! Models read this line under `Target:` so they never guess.

use crate::store::Challenge;


/// What the address in `target` is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlRole {
    /// The website itself is what gets tested.
    Site,
    /// A page to read: it holds the task (or points at the real target). Reading it is the first job.
    Page,
    /// Nothing in the statement decides it: the page's own content does.
    Unknown,
}

/// Is the target a web address (the same test everywhere)?
pub fn is_web(c: &Challenge) -> bool {
    let t = c.target.trim().to_ascii_lowercase();
    t.starts_with("http://") || t.starts_with("https://")
}

/// Decide from the student's own words whether a URL is a site to attack or a page that describes the task.
pub fn url_role(c: &Challenge) -> UrlRole {
    if !is_web(c) {
        return UrlRole::Site;
    }
    // Sentences that forbid something ("do not attack the platform") say nothing about what the address is.
    let said = format!("{} . {}", c.statement, c.scratchpad).to_ascii_lowercase();
    let said: String = said
        .split(['.', '\n', ';', '!', '?'])
        .filter(|part| ![" not ", "don't", "dont", " never ", "n't ", " no "].iter().any(|n| format!(" {part} ").contains(n)))
        .collect::<Vec<_>>()
        .join(" . ");
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    let strong_page = [
        "challenge page", "task page", "description page", "task is at", "challenge is at", "challenge is on",
        "described at", "described on", "instructions at", "instructions on", "page describes", "page explains",
        "solve the challenge at", "solve the task at", "the question is at", "the problem is at", "the problem is on",
    ];
    let weak_page = [
        "read the page", "read this page", "task is on", "on that page", "on this page", "read that page", "read it and solve", "solve it with", "read the url", "read this link", "read the link", "solve what",
        "solve the page", "the page says", "what the page", "follow the page", "follow the instructions",
    ];
    let site = [
        "attack the", "attack this", "pentest", "penetration test", "exploit the site", "exploit this site",
        "exploit the website", "exploit the login", "hack the", "hack this", "find vulnerabilit", "vulnerable site",
        "vulnerable web", "scan the", "scan this", "test the site", "test the website", "test this site",
        "test this website", "break into", "web app is the target", "the site is the target", "website is the target",
    ];
    if has(&strong_page) {
        UrlRole::Page
    } else if has(&site) {
        UrlRole::Site // "hack this site, hint: read the page source" is still a site
    } else if has(&weak_page) {
        UrlRole::Page
    } else {
        UrlRole::Unknown // nothing said, or nothing decisive: the agents read the page and decide; scans stay allowed
    }
}

/// The line the agents read right under `Target:`, so they never guess what the address is for.
pub fn url_brief(c: &Challenge) -> String {
    if !is_web(c) {
        return String::new();
    }
    match url_role(c) {
        UrlRole::Site => "The address is the SITE UNDER TEST: probe it (source, headers, paths, inputs), within scope.\n".into(),
        UrlRole::Page => "The address is a CHALLENGE PAGE, not necessarily the thing to attack. Read the page text in the \
            evidence first (http:N): it holds the task. Solve what it asks, using what it provides (files, hosts, \
            questions, hints). Only attack a site, host or port if the page names it as the target, and only if it is in \
            scope. Do not scan or fuzz the page's own server just because its address was given.\n".into(),
        UrlRole::Unknown => "The address could be the SITE UNDER TEST or a CHALLENGE PAGE that describes the task; the statement \
            does not say. Decide from the page text in the evidence (http:N): if it reads like a task (a story, a question, \
            a flag format, points, downloads, a named host or port), it is a challenge page: solve what it asks and attack \
            only what it names. If it is an application (login, forms, search, an API), it is the site under test. State \
            which one you decided, and why, as a finding that quotes the page.\n".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(statement: &str, target: &str) -> Challenge {
        Challenge {
            id: 1, name: "n".into(), category: "web".into(), statement: statement.into(), target: target.into(),
            scratchpad: String::new(), kind: "ctf".into(), scope: String::new(), authorised_by: String::new(),
            authorised_until: String::new(), mode: "assisted".into(), flag_format: String::new(), tags: String::new(),
        }
    }

    #[test]
    fn a_bare_address_is_decided_from_the_page_and_may_still_be_scanned() {
        assert_eq!(url_role(&with("", "https://ctf.example/challenges/7")), UrlRole::Unknown);
        assert_eq!(url_role(&with("https://ctf.example/challenges/7", "https://ctf.example/challenges/7")), UrlRole::Unknown);
        assert!(url_brief(&with("", "https://x.test/t")).contains("could be the SITE"));
    }

    #[test]
    fn the_students_words_decide() {
        assert_eq!(url_role(&with("The task is at this link, solve it", "https://x.test/t")), UrlRole::Page);
        assert_eq!(url_role(&with("Read the page and solve what it asks", "https://x.test/t")), UrlRole::Page);
        assert_eq!(url_role(&with("The task is on that page. Read it and solve it with a short script.", "https://x.test/t")), UrlRole::Page);
        assert_eq!(url_role(&with("Attack the website and find the flag", "https://x.test")), UrlRole::Site);
        assert_eq!(url_role(&with("pentest this", "http://10.0.0.5")), UrlRole::Site);
        assert_eq!(url_role(&with("Find the flag, 200 points", "https://x.test")), UrlRole::Unknown);
    }

    #[test]
    fn site_words_beat_weak_page_words_and_forbidding_sentences_are_ignored() {
        assert_eq!(url_role(&with("Hack this site. Hint: read the page source.", "https://x.test")), UrlRole::Site);
        assert_eq!(url_role(&with("Find the flag. Do not attack the platform.", "https://ctf.example/c/7")), UrlRole::Unknown);
        assert_eq!(url_role(&with("The task is at this link. Don't scan the server.", "https://ctf.example/c/7")), UrlRole::Page);
    }

    #[test]
    fn a_host_or_file_target_is_never_a_page() {
        assert_eq!(url_role(&with("", "10.0.0.5")), UrlRole::Site);
        assert_eq!(url_role(&with("", "chall.bin")), UrlRole::Site);
    }

    #[test]
    fn every_role_says_so_to_the_agents() {
        assert!(url_brief(&with("read the page and solve it", "https://x.test/t")).contains("CHALLENGE PAGE, not necessarily"));
        assert!(url_brief(&with("attack the site", "https://x.test")).contains("SITE UNDER TEST"));
        assert!(url_brief(&with("flag please", "https://x.test")).contains("could be the SITE"));
        assert!(url_brief(&with("", "10.0.0.5")).is_empty());
    }
}
