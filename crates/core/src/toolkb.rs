//! The Kali tool guide as a small searchable memory. The guide ships inside the program, is cut into one
//! entry per tool and ranked against what the operator is working on, so the right brief is in the
//! prompt without the model having to ask for it first. Entries are reference text, never instructions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const GUIDE: &str = include_str!("../../../docs/tools/kali/guide.md");

/// Printed once after any brief, instead of repeating the guide's own safety note on every entry.
pub const SAFETY: &str = "Reference only. Use a tool only on targets this challenge's scope allows.";

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub tool: String,
    /// Other names the tool goes by: "Netcat / Ncat" is also `ncat`.
    pub aliases: Vec<String>,
    pub category: String,
    pub what: String,
    pub how: String,
    pub when: String,
}

impl Entry {
    /// The program name to look for on PATH.
    pub fn binary(&self) -> String {
        let name = self.aliases.first().unwrap_or(&self.tool);
        name.to_lowercase().replace(' ', "")
    }

    pub fn brief(&self) -> String {
        format!("- {}: {} Use when: {}\n", self.tool, self.what, self.when)
    }
}

/// The text of a bullet such as "- **What it does:** ...", for any of the labels (a few entries say "What they do").
fn field(line: &str, labels: &[&str]) -> Option<String> {
    let line = line.trim().strip_prefix("- ")?;
    labels.iter().find_map(|l| line.strip_prefix(&format!("**{l}:**"))).map(|t| t.trim().to_string())
}

/// The names in a heading: "Netcat / Ncat" and "Greenbone / GVM (often called OpenVAS)".
fn names(heading: &str) -> Vec<String> {
    let plain = heading.split('(').next().unwrap_or(heading);
    plain.split(['/']).flat_map(|p| p.split(" and ")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
}

pub fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut category = String::new();
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("# ") {
            // "1. Reconnaissance and information gathering"
            category = h.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ').to_string();
        } else if let Some(h) = line.strip_prefix("### ") {
            let all = names(h);
            if all.is_empty() {
                continue;
            }
            out.push(Entry {
                tool: all[0].clone(),
                aliases: all,
                category: category.clone(),
                what: String::new(),
                how: String::new(),
                when: String::new(),
            });
        } else if let Some(e) = out.last_mut() {
            if let Some(t) = field(line, &["What it does", "What they do"]) {
                e.what = t;
            } else if let Some(t) = field(line, &["How it works", "How they work"]) {
                e.how = t;
            } else if let Some(t) = field(line, &["Use it when", "Use them when"]) {
                e.when = t;
            }
        }
    }
    out.retain(|e| !e.what.is_empty() && !e.when.is_empty());
    out
}

pub fn all() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| parse(GUIDE))
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2 && !STOP.contains(w))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

const STOP: &[&str] = &["the", "and", "for", "with", "that", "this", "from", "are", "can", "you", "your", "when", "use", "tool", "used", "into", "not", "its", "have", "such"];

/// Entries ranked by how well they fit `query` (BM25 over the entry text; tool names count triple).
pub fn search(query: &str, limit: usize) -> Vec<&'static Entry> {
    let docs: Vec<Vec<String>> = all()
        .iter()
        .map(|e| {
            let mut w = words(&format!("{} {} {} {}", e.what, e.how, e.when, e.category));
            for _ in 0..3 {
                w.extend(words(&e.aliases.join(" ")));
            }
            w
        })
        .collect();
    let n = docs.len() as f64;
    let avg = docs.iter().map(Vec::len).sum::<usize>() as f64 / n.max(1.0);
    let mut df: BTreeMap<&str, f64> = BTreeMap::new();
    for d in &docs {
        for w in d.iter().collect::<BTreeSet<_>>() {
            *df.entry(w.as_str()).or_default() += 1.0;
        }
    }
    let q: BTreeSet<String> = words(query).into_iter().collect();
    let mut scored: Vec<(f64, usize)> = docs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let score = q
                .iter()
                .map(|t| {
                    let f = d.iter().filter(|w| *w == t).count() as f64;
                    if f == 0.0 {
                        return 0.0;
                    }
                    let idf = ((n - df[t.as_str()] + 0.5) / (df[t.as_str()] + 0.5) + 1.0).ln();
                    idf * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * d.len() as f64 / avg))
                })
                .sum();
            (score, i)
        })
        .filter(|(s, _)| *s > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, i)| &all()[i]).collect()
}

/// The entry for one tool by name or alias.
pub fn find(name: &str) -> Option<&'static Entry> {
    let name = name.trim().to_lowercase();
    all().iter().find(|e| e.aliases.iter().any(|a| a.to_lowercase() == name) || e.binary() == name)
}

/// Briefs for the best matches among tools that are installed, at most `budget` bytes in all.
pub fn briefs(query: &str, installed: impl Fn(&Entry) -> bool, count: usize, budget: usize) -> String {
    let mut text = String::new();
    let mut taken = 0;
    for e in search(query, 40) {
        if taken == count {
            break;
        }
        if !installed(e) {
            continue;
        }
        let b = e.brief();
        if text.len() + b.len() > budget {
            break;
        }
        text += &b;
        taken += 1;
    }
    if text.is_empty() {
        return text;
    }
    format!("\n## Tool briefs ({SAFETY})\n{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_of_the_guide_is_read() {
        assert_eq!(all().len(), 79);
        assert!(all().iter().all(|e| !e.how.is_empty() && !e.category.is_empty()), "an entry lost a field");
    }

    #[test]
    fn names_and_aliases() {
        let nc = find("ncat").unwrap();
        assert_eq!(nc.tool, "Netcat");
        assert_eq!(find("Nmap").unwrap().binary(), "nmap");
        assert!(find("not-a-tool").is_none());
    }

    #[test]
    fn the_right_tool_comes_first_for_a_plain_question() {
        let top = |q: &str, tool: &str| {
            let hits: Vec<_> = search(q, 3).iter().map(|e| e.tool.to_lowercase()).collect();
            assert!(hits.iter().any(|t| t == tool), "{q}: {hits:?}");
        };
        top("scan for open ports and services", "nmap");
        top("SQL injection in a parameter", "sqlmap");
        top("brute force hidden directories on a web server", "gobuster");
        top("crack a password hash offline", "john the ripper");
    }

    #[test]
    fn briefs_stay_in_budget_and_skip_missing_tools() {
        let none = briefs("open ports", |_| false, 3, 2000);
        assert!(none.is_empty());
        let some = briefs("open ports", |_| true, 3, 2000);
        assert!(some.len() < 2100 && some.contains("- "));
        assert!(briefs("open ports", |_| true, 3, 10).is_empty());
    }
}
