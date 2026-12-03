//! The report made when a challenge is SOLVED: what was solved and how, with pictures.
//!
//! Made only on success, never for a failed or unfinished challenge. A challenge counts as solved when a flag that
//! was not rejected was found in the output of a step that really ran, or a person marked a flag verified or
//! submitted. Everything in the report is drawn from the record (the runs, scripts, findings and the screenshots
//! taken at that moment): the program writes it, no model does.

use crate::report::{CSS, bars, count_by, esc, flags_block, program_of, scope_block};
use base64::Engine;
use deck_core::Deck;
use deck_core::Result;
use deck_core::store::Challenge;

/// A picture for the report: a caption and JPEG bytes.
pub struct Shot {
    pub caption: String,
    pub jpeg: Vec<u8>,
}

/// Was this flag found in the output of a step that ran? Phantom writes that source as "run 5" (older notes: "run:5").
pub fn from_run(source: &str) -> bool {
    source.starts_with("run ") || source.starts_with("run:")
}

/// Is this flag's source that very run?
fn from_this_run(source: &str, run: i64) -> bool {
    source == format!("run {run}") || source == format!("run:{run}")
}

/// The flags that make this challenge solved: `(value, where it was found)`. Empty means not solved.
pub fn solved_flags(deck: &Deck, c: &Challenge) -> Result<Vec<(String, String)>> {
    Ok(deck
        .store
        .flag_states(c.id)?
        .into_iter()
        .filter(|(_, source, state)| state != "rejected" && (state == "verified" || state == "submitted" || from_run(source)))
        .map(|(value, source, _)| (value, source))
        .collect())
}

/// A key for the set of flags that solved it, so the report is made once per solution (not again for the same flags).
pub fn solution_key(flags: &[(String, String)]) -> String {
    let mut values: Vec<&str> = flags.iter().map(|(v, _)| v.as_str()).collect();
    values.sort_unstable();
    values.join("|")
}

/// A readable title: a challenge made from a pasted address is named by that address, so use the page, not the text.
fn title_of(c: &Challenge) -> String {
    let name = c.name.trim();
    if !(name.starts_with("http://") || name.starts_with("https://")) {
        return name.to_string();
    }
    let target = if c.target.trim().is_empty() { name.split_whitespace().next().unwrap_or(name) } else { c.target.trim() };
    target.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string()
}

/// A short heading for a step: its purpose, else the start of the command on one line.
fn heading(purpose: Option<&str>, command: &str) -> String {
    let text = purpose.filter(|p| !p.is_empty()).unwrap_or(command);
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 80 { format!("{}...", one.chars().take(80).collect::<String>()) } else { one }
}

fn minutes(ms: i64) -> String {
    let secs = ms / 1000;
    if secs < 90 { format!("{secs} s") } else { format!("{} min {} s", secs / 60, secs % 60) }
}

/// The whole "solved" report as one HTML page.
pub fn html(deck: &Deck, c: &Challenge, shots: &[Shot]) -> Result<String> {
    let flags = solved_flags(deck, c)?;
    let mut runs = deck.store.runs(c.id, 500)?;
    runs.reverse();
    let proposals = deck.store.proposals(c.id)?;
    let findings = deck.store.findings(c.id)?;
    let hypotheses = deck.store.hypotheses(c.id)?;
    let today = deck_core::deck::today();

    let first = runs.first().map(|r| r.created_at);
    let last = runs.last().map(|r| r.created_at);
    let took = match (first, last) {
        (Some(a), Some(b)) if b >= a => format!("{} between the first and last step", minutes(b - a)),
        _ => "no steps were run".into(),
    };

    let mut h = format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>Solved: {}</title><style>{CSS}\
        .win{{background:#ecfdf5;border:1.5pt solid #10b981;border-radius:8pt;padding:10pt 14pt;margin:8pt 0}}\
        .win b{{font-size:15pt;color:#065f46}}.shot{{margin:8pt 0;page-break-inside:avoid}}\
        .shot img{{width:100%;border:1pt solid #cbd5e1;border-radius:4pt}}.step{{margin:8pt 0;page-break-inside:avoid}}\
        .step .n{{display:inline-block;background:#10b981;color:white;border-radius:50%;width:15pt;height:15pt;text-align:center;font-weight:700;margin-right:6pt}}\
        </style></head><body>", esc(&title_of(c)));
    h += &format!(
        "<div class=\"cover\"><div class=\"muted\">Phantom solve report</div><h1>Solved: {}</h1><div>{} · {} · {}</div></div>",
        esc(&title_of(c)),
        esc(&c.category),
        esc(&c.kind),
        esc(&today)
    );

    // The answer first: what a reader wants.
    h += "<div class=\"win\"><b>The answer</b>";
    for (value, source) in &flags {
        h += &format!("<div class=\"quote\" style=\"margin-top:5pt\">{}</div><div class=\"muted\">found in {}</div>", esc(value), esc(source));
    }
    h += &format!("<div class=\"muted\" style=\"margin-top:5pt\">{} steps run, {}.</div></div>", runs.len(), esc(&took));

    h += &scope_block(deck, c)?;

    h += "<h2>The task</h2>";
    if !c.statement.trim().is_empty() {
        h += &format!("<p>{}</p>", esc(&deck_core::memory::shorten(&c.statement, 1_500)));
    }
    if !c.target.trim().is_empty() {
        h += &format!("<p class=\"muted\">Target: {}</p>", esc(&c.target));
    }

    // How it was solved: the steps that ran, in order, each with what it printed.
    h += "<h2>How it was solved</h2>";
    if runs.is_empty() {
        h += "<p class=\"muted\">No steps were recorded.</p>";
    }
    for (i, r) in runs.iter().enumerate() {
        let command = &r.command;
        let found = flags.iter().any(|(_, source)| from_this_run(source, r.id));
        // The proposal behind this run, for its purpose and, for a script, its full text.
        let proposal = proposals.iter().find(|p| p.run_id == Some(r.id));
        h += &format!(
            "<div class=\"step\"><span class=\"n\">{}</span><b>{}</b>{}",
            i + 1,
            esc(&heading(proposal.map(|p| p.purpose.as_str()), command)),
            if found { " <span class=\"sev\" style=\"background:#10b981\">flag found here</span>" } else { "" }
        );
        h += &format!("<div class=\"cmd\">$ {}</div>", esc(command));
        if let Some(p) = proposal.filter(|p| !p.script.is_empty()) {
            h += &format!("<div class=\"quote\">{}</div>", esc(&deck_core::memory::shorten(&p.script, 2_500)));
        }
        h += &format!(
            "<div class=\"muted\">exit {} · {:.1} s</div><div class=\"quote\">{}</div></div>",
            r.exit_code.map_or("-".into(), |c| c.to_string()),
            r.duration_ms as f64 / 1000.0,
            esc(&deck_core::memory::shorten(r.preview.trim(), 900))
        );
    }

    // Pictures: taken at the moment of the solve.
    if !shots.is_empty() {
        h += "<h2>What it looked like</h2>";
        for s in shots {
            h += &format!(
                "<div class=\"shot\"><img src=\"data:image/jpeg;base64,{}\" alt=\"\"/><div class=\"muted\">{}</div></div>",
                base64::engine::general_purpose::STANDARD.encode(&s.jpeg),
                esc(&s.caption)
            );
        }
    } else {
        h += "<h2>What it looked like</h2><p class=\"muted\">No screenshot could be taken at the moment of the solve.</p>";
    }

    h += "<h2>Tools used</h2>";
    h += &bars(&count_by(runs.iter().map(|r| program_of(&r.command))), "#38bdf8");

    let supported: Vec<_> = hypotheses.iter().filter(|x| x.status == "supported").collect();
    if !supported.is_empty() {
        h += "<h2>What the record supports</h2><ul>";
        for x in supported {
            h += &format!("<li>{}</li>", esc(&x.text));
        }
        h += "</ul>";
    }
    if !findings.is_empty() {
        h += "<h2>Findings along the way</h2>";
        h += &crate::report::findings_block(&findings, false);
    }
    h += &flags_block(&deck.store.flag_states(c.id)?);

    h += "<h2>How this report was made</h2><p class=\"muted\">Made by Phantom, not by a model, from the recorded runs, scripts, \
        findings and the screenshots taken when the flag was found. It is made only when a challenge is solved: a flag that was \
        not rejected was found in the output of a step that ran, or a person verified or submitted it. Tool output and page text \
        are untrusted data and shown as quoted text only. It does not say how else the challenge could have been solved.</p></body></html>";
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_flags_give_the_same_key_in_any_order() {
        let a = vec![("flag{b}".to_string(), "run:2".to_string()), ("flag{a}".to_string(), "run:1".to_string())];
        let b = vec![("flag{a}".to_string(), "run:1".to_string()), ("flag{b}".to_string(), "run:2".to_string())];
        assert_eq!(solution_key(&a), solution_key(&b));
        assert_ne!(solution_key(&a), solution_key(&a[..1]));
    }

    #[test]
    fn only_a_real_flag_solves_it_and_a_report_names_the_step_and_the_picture() {
        let (root, deck, c) = crate::investigate::report_fixture("solved");
        // The fixture has findings and runs; add a flag found in a run, and a rejected one that must not count.
        let run = deck.store.runs(c.id, 1).unwrap().first().map(|r| r.id).unwrap_or(1);
        deck.store.add_flag(c.id, "flag{decoy_000}", "file a.bin").unwrap();
        // the way Phantom really writes it: "run 5"
        deck.store.add_flag(c.id, "flag{spaced_run_9}", "run 9").unwrap();
        assert_eq!(solved_flags(&deck, &c).unwrap().len(), 1);
        deck.store.set_flag_state(c.id, "flag{spaced_run_9}", "rejected").unwrap();
        assert!(solved_flags(&deck, &c).unwrap().is_empty(), "a flag only seen inside a file is not a solve");
        deck.store.add_flag(c.id, "flag{real_123}", &format!("run:{run}")).unwrap();
        deck.store.set_flag_state(c.id, "flag{decoy_000}", "rejected").unwrap();
        let flags = solved_flags(&deck, &c).unwrap();
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].0, "flag{real_123}");
        let page = html(&deck, &c, &[Shot { caption: "The window at the moment of the solve".into(), jpeg: vec![0xff, 0xd8, 0xff, 0xd9] }]).unwrap();
        assert!(page.contains("flag{real_123}") && page.contains("The answer") && page.contains("How it was solved"));
        assert!(page.contains("data:image/jpeg;base64,") && page.contains("at the moment of the solve"));
        assert!(!page.contains("flag{decoy_000}</div>"), "the rejected flag is not the answer");
        let none = html(&deck, &c, &[]).unwrap();
        assert!(none.contains("No screenshot could be taken"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_pasted_address_title_is_the_page_and_long_commands_are_shortened() {
        let (root, _deck, mut c) = crate::investigate::report_fixture("solved3");
        c.name = "https://cryptopals.com/sets/1/challenges/3 The task is on that page. Read it...".into();
        c.target = "https://cryptopals.com/sets/1/challenges/3".into();
        assert_eq!(title_of(&c), "cryptopals.com/sets/1/challenges/3");
        c.name = "My lab".into();
        assert_eq!(title_of(&c), "My lab");
        let long = "python3 -I -c 'h=1b37373331363f78151b7f2b783431333d78397828372d363c78373e783a393b3736;b=bytes.fromhex(h);best=max(range(256))'";
        let h = heading(None, long);
        assert!(h.ends_with("...") && h.chars().count() <= 83, "{h}");
        assert_eq!(heading(Some("Decode the hex string"), long), "Decode the hex string");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_person_verifying_a_flag_counts_too() {
        let (root, deck, c) = crate::investigate::report_fixture("solved2");
        deck.store.add_flag(c.id, "flag{by_hand_7}", "page https://x.test").unwrap();
        assert!(solved_flags(&deck, &c).unwrap().is_empty());
        deck.store.set_flag_state(c.id, "flag{by_hand_7}", "verified").unwrap();
        assert_eq!(solved_flags(&deck, &c).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }
}
