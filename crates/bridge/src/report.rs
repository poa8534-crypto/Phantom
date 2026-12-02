//! The report: a PDF made from what was recorded, never from what a model says it saw.
//!
//! The pipeline is fixed and documented in `docs/REPORT.md`: recorded rows become one self-contained HTML page
//! (every piece of text escaped, charts drawn as inline SVG, nothing fetched), and WeasyPrint turns the page into
//! a PDF inside the same no-network sandbox that isolated tool runs use.

use deck_core::deck::Deck;
use deck_core::store::{Challenge, Finding, Run, SEVERITIES};
use deck_core::Result;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Every character that could open a tag, an attribute or an entity.
pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && c != '\n' && c != '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn colour(severity: &str) -> &'static str {
    match severity {
        "critical" => "#b91c1c",
        "high" => "#ea580c",
        "medium" => "#d97706",
        "low" => "#2563eb",
        "info" => "#059669",
        _ => "#94a3b8",
    }
}

/// Counts per severity, in the fixed order of `SEVERITIES`. Includes zero counts.
pub fn by_severity(findings: &[Finding]) -> Vec<(&'static str, usize)> {
    SEVERITIES.iter().map(|s| (*s, findings.iter().filter(|f| f.severity == *s).count())).collect()
}

/// A donut chart. Slices come from the counts exactly; an empty chart says so instead of drawing a ring.
pub fn donut(counts: &[(&str, usize)]) -> String {
    let total: usize = counts.iter().map(|(_, n)| n).sum();
    if total == 0 {
        return "<p class=\"muted\">No findings were recorded, so there is nothing to chart.</p>".into();
    }
    let (r, circ) = (52.0_f64, 2.0 * std::f64::consts::PI * 52.0);
    let mut offset = 0.0;
    let mut arcs = String::new();
    for (name, n) in counts.iter().filter(|(_, n)| *n > 0) {
        let len = circ * *n as f64 / total as f64;
        arcs += &format!(
            "<circle cx=\"70\" cy=\"70\" r=\"{r}\" fill=\"none\" stroke=\"{}\" stroke-width=\"22\" stroke-dasharray=\"{len:.2} {:.2}\" stroke-dashoffset=\"{:.2}\" transform=\"rotate(-90 70 70)\"><title>{name}: {n}</title></circle>",
            colour(name),
            circ - len,
            -offset
        );
        offset += len;
    }
    let mut legend = String::new();
    for (name, n) in counts {
        legend += &format!(
            "<div class=\"key\"><span class=\"dot\" style=\"background:{}\"></span>{} <b>{}</b> <span class=\"muted\">({:.0}%)</span></div>",
            colour(name),
            esc(name),
            n,
            100.0 * *n as f64 / total as f64
        );
    }
    format!("<div class=\"donut\"><svg viewBox=\"0 0 140 140\" width=\"150\" height=\"150\">{arcs}<text x=\"70\" y=\"66\" text-anchor=\"middle\" font-size=\"22\" font-weight=\"700\">{total}</text><text x=\"70\" y=\"84\" text-anchor=\"middle\" font-size=\"10\" fill=\"#64748b\">findings</text></svg><div>{legend}</div></div>")
}

/// Horizontal bars, longest first, each as wide as its share of the largest.
pub fn bars(rows: &[(String, usize)], fill: &str) -> String {
    let max = rows.iter().map(|(_, n)| *n).max().unwrap_or(0);
    if max == 0 {
        return "<p class=\"muted\">Nothing recorded.</p>".into();
    }
    let mut out = String::from("<table class=\"bars\">");
    for (label, n) in rows {
        out += &format!(
            "<tr><td class=\"l\">{}</td><td><div class=\"bar\" style=\"width:{:.1}%;background:{fill}\"></div></td><td class=\"n\">{n}</td></tr>",
            esc(label),
            100.0 * *n as f64 / max as f64
        );
    }
    out + "</table>"
}

pub(crate) fn program_of(command: &str) -> String {
    let mut words = command.split_whitespace();
    let first = words.next().unwrap_or("");
    let name = if first == "timeout" { words.nth(1).unwrap_or(first) } else { first };
    name.rsplit('/').next().unwrap_or(name).to_string()
}

pub(crate) fn source_kind(source: &str) -> String {
    source.split(':').next().filter(|k| !k.is_empty()).unwrap_or("statement").to_string()
}

pub(crate) fn count_by<I: IntoIterator<Item = String>>(items: I) -> Vec<(String, usize)> {
    let mut map: BTreeMap<String, usize> = BTreeMap::new();
    for i in items {
        *map.entry(i).or_default() += 1;
    }
    let mut rows: Vec<_> = map.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows
}

fn clock(ms: i64) -> String {
    let secs = ms / 1000;
    let (h, m) = ((secs / 3600) % 24, (secs / 60) % 60);
    format!("{h:02}:{m:02}")
}

pub(crate) const CSS: &str = "@page{size:A4;margin:16mm 15mm 18mm;@bottom-center{content:'Page ' counter(page) ' of ' counter(pages);font-size:8pt;color:#64748b}}
body{font-family:'DejaVu Sans',sans-serif;font-size:9.5pt;color:#0f172a;line-height:1.45}
h1{font-size:24pt;margin:0 0 4pt;color:#064e3b}h2{font-size:13pt;margin:18pt 0 6pt;color:#064e3b;border-bottom:1.5pt solid #10b981;padding-bottom:3pt}
.muted{color:#64748b}.cover{border-left:5pt solid #10b981;padding:4pt 0 4pt 12pt;margin-bottom:12pt}
.tiles{display:flex;gap:8pt;margin:8pt 0}.tile{flex:1;border:1pt solid #cbd5e1;border-radius:6pt;padding:8pt;text-align:center}.tile b{font-size:18pt;display:block}
.donut{display:flex;gap:16pt;align-items:center}.key{margin:2pt 0}.dot{display:inline-block;width:8pt;height:8pt;border-radius:50%;margin-right:5pt}
table{border-collapse:collapse;width:100%}th,td{text-align:left;vertical-align:top;padding:4pt 5pt;border-bottom:.5pt solid #e2e8f0}th{font-size:8pt;text-transform:uppercase;color:#64748b}
.bars td.l{width:22%;font-family:'DejaVu Sans Mono',monospace;font-size:8pt}.bars td.n{width:6%;text-align:right}.bar{height:9pt;border-radius:2pt}
.sev{color:white;border-radius:3pt;padding:1pt 5pt;font-size:8pt;font-weight:700;text-transform:uppercase}
.quote{font-family:'DejaVu Sans Mono',monospace;font-size:8pt;background:#f1f5f9;padding:3pt 5pt;border-radius:3pt;white-space:pre-wrap;word-break:break-all}
.cmd{font-family:'DejaVu Sans Mono',monospace;font-size:7.5pt;word-break:break-all}tr{page-break-inside:avoid}.note{background:#f0fdf4;border:1pt solid #86efac;border-radius:5pt;padding:6pt 8pt;margin:6pt 0}";

/// What was allowed, by whom, until when.
pub(crate) fn scope_block(deck: &Deck, c: &Challenge) -> Result<String> {
    let record = deck_core::verify::record(&deck.store, c.id)?;
    let mut h = String::from("<h2>Scope and authorisation</h2><table>");
    let row = |k: &str, v: &str| format!("<tr><th>{}</th><td>{}</td></tr>", esc(k), esc(v));
    h += &row("Target", if c.target.trim().is_empty() { "none recorded" } else { &c.target });
    if let Some(r) = &record {
        let how = match r.answer.as_str() {
            "lab" => "practice lab".to_string(),
            "contest" => format!("contest platform: {}", r.platform),
            "client" => format!("client work, allowed by {} until {}", r.by, r.until),
            _ => "not confirmed: nothing was tested".to_string(),
        };
        h += &row("Permission", &how);
        h += &row("Hosts confirmed", &r.hosts.replace('\n', ", "));
    } else {
        h += &row("Permission", "no confirmation recorded");
    }
    if !c.scope.trim().is_empty() {
        h += &row("Scope list", &c.scope);
    }
    Ok(h + "</table>")
}

/// The findings table, worst first (or in the order they were recorded).
pub(crate) fn findings_block(findings: &[Finding], worst_first: bool) -> String {
    if findings.is_empty() {
        return "<p class=\"muted\">No findings were recorded.</p>".into();
    }
    let mut h = String::from("<table><tr><th>#</th><th>Severity</th><th>Finding</th></tr>");
    let mut ordered: Vec<&Finding> = findings.iter().collect();
    if worst_first {
        ordered.sort_by_key(|f| SEVERITIES.iter().position(|s| *s == f.severity).unwrap_or(9));
    }
    for f in ordered {
        h += &format!(
            "<tr><td>F{}</td><td><span class=\"sev\" style=\"background:{}\">{}</span></td><td>{}<div class=\"muted\">source: {}</div>{}</td></tr>",
            f.id,
            colour(&f.severity),
            esc(&f.severity),
            esc(&f.text),
            esc(&f.source),
            if f.quote.is_empty() { String::new() } else { format!("<div class=\"quote\">{}</div>", esc(&f.quote)) }
        );
    }
    h + "</table>"
}

pub(crate) fn flags_block(flags: &[(String, String, String)]) -> String {
    if flags.is_empty() {
        return String::new();
    }
    let mut h = String::from("<h2>Flags</h2><table><tr><th>State</th><th>Value</th><th>Found in</th></tr>");
    for (value, source, state) in flags {
        h += &format!("<tr><td>{}</td><td class=\"cmd\">{}</td><td>{}</td></tr>", esc(state), esc(value), esc(source));
    }
    h + "</table>"
}

pub(crate) fn runs_block(runs: &[Run]) -> String {
    if runs.is_empty() {
        return "<p class=\"muted\">Nothing was run.</p>".into();
    }
    let mut h = String::from("<table><tr><th>Time</th><th>Command</th><th>Exit</th><th>Seconds</th></tr>");
    for r in runs {
        h += &run_row(r);
    }
    h + "</table>"
}

/// The whole report as one HTML page.
pub fn html(deck: &Deck, c: &Challenge) -> Result<String> {
    let findings = deck.store.findings(c.id)?;
    let runs = {
        let mut r = deck.store.runs(c.id, 500)?;
        r.reverse();
        r
    };
    let flags = deck.store.flag_states(c.id)?;
    let today = deck_core::deck::today();
    let counts = by_severity(&findings);
    let rated = findings.iter().filter(|f| f.severity != "unrated").count();
    let by_model = findings.iter().filter(|f| f.severity_by == "model").count();
    let failed = runs.iter().filter(|r| r.exit_code.is_some_and(|c| c != 0)).count();

    let mut h = format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>{CSS}</style></head><body>", esc(&c.name));
    h += &format!(
        "<div class=\"cover\"><div class=\"muted\">Phantom security report</div><h1>{}</h1><div>{} · {} · generated {}</div></div>",
        esc(&c.name),
        esc(&c.category),
        esc(&c.kind),
        esc(&today)
    );

    h += &scope_block(deck, c)?;

    // Summary: counts only, so nothing here is more than what was recorded.
    h += "<h2>Summary</h2><div class=\"tiles\">";
    for (label, n) in [("Findings", findings.len()), ("Steps run", runs.len()), ("Steps that failed", failed), ("Flags", flags.len())] {
        h += &format!("<div class=\"tile\"><b>{n}</b>{label}</div>");
    }
    h += "</div>";
    h += &format!(
        "<div class=\"note\">Every finding below was recorded together with the exact text that supports it. {rated} of {} findings carry a severity; {by_model} of those were estimated by the analyst model and the rest were set by you. Unrated findings are shown as their own group, not guessed.</div>",
        findings.len()
    );

    h += "<h2>Findings by severity</h2>";
    h += &donut(&counts);
    h += "<h2>Where the findings came from</h2>";
    h += &bars(&count_by(findings.iter().map(|f| source_kind(&f.source))), "#10b981");
    h += "<h2>Tools used</h2>";
    h += &bars(&count_by(runs.iter().map(|r| program_of(&r.command))), "#38bdf8");

    h += "<h2>Findings</h2>";
    h += &findings_block(&findings, true);

    h += &flags_block(&flags);
    h += "<h2>What was run</h2>";
    h += &runs_block(&runs);

    h += "<h2>How this report was made</h2><p class=\"muted\">Generated by Phantom from the recorded runs, findings and your answers on the permission card. Tool output and page text are untrusted data and are shown as quoted text only. The report lists what was found; it does not say what is not there.</p></body></html>";
    Ok(h)
}

fn run_row(r: &Run) -> String {
    format!(
        "<tr><td>{}</td><td class=\"cmd\">{}</td><td>{}</td><td>{:.1}</td></tr>",
        clock(r.created_at),
        esc(&r.command),
        r.exit_code.map_or("-".into(), |c| c.to_string()),
        r.duration_ms as f64 / 1000.0
    )
}

/// The folder a challenge's reports are written to, and listed from.
pub fn folder(deck: &Deck, challenge: i64) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let folder = deck.paths.data.join(format!("outputs/reports/{challenge}"));
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    Ok(folder)
}

pub fn stamp() -> String {
    let ms = deck_core::store::now();
    format!("{}-{:02}{:02}{:02}", deck_core::deck::today().replace('-', ""), (ms / 3_600_000) % 24, (ms / 60_000) % 60, (ms / 1000) % 60)
}

/// Turn an HTML page into a PDF with WeasyPrint, in the no-network sandbox, with only `folder` writable.
pub fn convert(folder: &std::path::Path, html_name: &str, pdf_name: &str) -> Result<()> {
    let weasy = deck_core::kits::which("weasyprint").ok_or("PDF reports need WeasyPrint: sudo apt install weasyprint")?;
    let mut words = deck_core::sandbox::command(folder, &weasy.to_string_lossy(), &[html_name.to_string(), pdf_name.to_string()]);
    // Fonts are found through /etc/fonts, which the plain sandbox does not show.
    let at = words.iter().position(|w| w == "--").unwrap_or(0);
    words.splice(at..at, ["--ro-bind-try".to_string(), "/etc/fonts".into(), "/etc/fonts".into(), "--ro-bind-try".into(), "/usr/share/fonts".into(), "/usr/share/fonts".into()]);
    let out = Command::new("bwrap").args(&words).stdin(Stdio::null()).output()?;
    if !out.status.success() || !folder.join(pdf_name).exists() {
        return Err(format!("the PDF could not be made: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")).into());
    }
    Ok(())
}

/// Make the standard report for a challenge. Returns the PDF's file name.
pub fn make(deck: &Deck, c: &Challenge) -> Result<String> {
    let page = html(deck, c)?;
    make_from(deck, c, &page, &format!("report-{}", stamp()))
}

/// Turn a finished HTML page into `<base>.pdf` in the challenge's reports folder.
pub fn make_from(deck: &Deck, c: &Challenge, html_page: &str, base: &str) -> Result<String> {
    let folder = folder(deck, c.id)?;
    let (page, pdf) = (format!("{base}.html"), format!("{base}.pdf"));
    std::fs::write(folder.join(&page), html_page)?;
    let made = convert(&folder, &page, &pdf);
    let _ = std::fs::remove_file(folder.join(&page));
    made?;
    deck.store.audit(c.id, "you", "made a report", &pdf)?;
    Ok(pdf)
}

/// The reports of a challenge: `(file name, bytes, modified milliseconds)`, newest first.
pub fn list(deck: &Deck, challenge: i64) -> Result<Vec<(String, u64, i64)>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(folder(deck, challenge)?)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".pdf") {
            continue;
        }
        let m = e.metadata()?;
        let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        out.push((name, m.len(), at));
    }
    out.sort_by(|a, b| b.2.cmp(&a.2));
    Ok(out)
}

/// The full path of one report, only if it is a plain PDF name inside the challenge's folder.
pub fn path_of(deck: &Deck, challenge: i64, name: &str) -> Result<PathBuf> {
    let plain = !name.is_empty() && name.ends_with(".pdf") && !name.contains(['/', '\\']) && !name.starts_with('.');
    let path = folder(deck, challenge)?.join(name);
    if !plain || !path.is_file() {
        return Err("no such report".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_the_target_cannot_become_markup() {
        let bad = "<script>alert(1)</script><img src=\"http://evil/x\" onerror='x'>&amp;";
        let out = esc(bad);
        assert!(!out.contains('<') && !out.contains('>') && !out.contains('"') && !out.contains('\''));
        assert!(out.contains("&amp;amp;"));
    }

    #[test]
    fn the_donut_adds_up_and_an_empty_one_says_so() {
        assert!(donut(&[("high", 0), ("low", 0)]).contains("nothing to chart"));
        let svg = donut(&[("high", 1), ("low", 3)]);
        assert!(svg.contains(">4<") && svg.contains("(75%)") && svg.contains("(25%)"));
    }

    #[test]
    fn bars_scale_to_the_largest() {
        let out = bars(&[("curl".into(), 4), ("nmap".into(), 2)], "#000");
        assert!(out.contains("width:100.0%") && out.contains("width:50.0%"));
        assert!(bars(&[], "#000").contains("Nothing recorded"));
    }

    #[test]
    fn programs_are_read_through_timeout_and_paths() {
        assert_eq!(program_of("timeout 30 /usr/bin/nmap -sV h"), "nmap");
        assert_eq!(program_of("curl -sS x"), "curl");
        assert_eq!(source_kind("run:12"), "run");
        assert_eq!(source_kind(""), "statement");
    }

    #[test]
    fn a_report_names_only_what_was_recorded_and_becomes_a_pdf() {
        let (root, deck, c) = crate::investigate::report_fixture("rep");
        deck.store.add_finding(c.id, "Page <b>links</b> an admin area", "run:1", "href=\"/admin\"").unwrap();
        let id = deck.store.findings(c.id).unwrap()[0].id;
        deck.store.set_severity(c.id, id, "medium", "you").unwrap();
        let page = html(&deck, &c).unwrap();
        assert!(page.contains("&lt;b&gt;links&lt;/b&gt;") && !page.contains("<b>links</b>"));
        assert!(page.contains("1 of 1 findings carry a severity; 0 of those were estimated"));
        if deck_core::kits::which("weasyprint").is_some() && deck_core::kits::which("bwrap").is_some() {
            let name = make(&deck, &c).unwrap();
            let path = path_of(&deck, c.id, &name).unwrap();
            assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
            assert_eq!(list(&deck, c.id).unwrap().len(), 1);
            assert!(path_of(&deck, c.id, "../x.pdf").is_err() && path_of(&deck, c.id, "nope.pdf").is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// `CTFDECK_DEMO_OUT=/some/file.pdf cargo test -p deck-bridge demo_report -- --ignored`: a filled report to look at.
    #[test]
    #[ignore]
    fn demo_report() {
        let out = std::env::var("CTFDECK_DEMO_OUT").expect("set CTFDECK_DEMO_OUT");
        let (root, deck, c) = crate::investigate::report_fixture("demo");
        let items = [("Server header reveals nginx 1.18.0", "run:1", "Server: nginx/1.18.0", "low"),
            ("Admin panel is reachable without a login", "run:2", "GET /admin 200 OK", "high"),
            ("Directory listing is enabled on /backup/", "run:3", "Index of /backup", "medium"),
            ("Session cookie lacks the Secure flag", "run:1", "Set-Cookie: sid=1; HttpOnly", "low"),
            ("The page links a staging host", "http:1", "href=\"//staging.example.test\"", "info"),
            ("A parameter reflects input unescaped", "run:4", "q=<b>x</b> echoed", "unrated")];
        for (t, s, q, sev) in items {
            deck.store.add_finding(c.id, t, s, q).unwrap();
            let id = deck.store.findings(c.id).unwrap().last().unwrap().id;
            if sev != "unrated" {
                deck.store.set_severity(c.id, id, sev, if sev == "high" { "you" } else { "model" }).unwrap();
            }
        }
        for (cmd, code) in [("curl -sS -i http://10.0.0.5", 0), ("whatweb -a 1 http://10.0.0.5", 0), ("nmap -sV --top-ports 100 10.0.0.5", 0), ("ffuf -u http://10.0.0.5/FUZZ -w common.txt", 1), ("nikto -h http://10.0.0.5", 0)] {
            deck.store.add_run(&deck_core::store::NewRun { challenge: c.id, command: cmd, exit_code: Some(code), preview: "", output_file: None, cached: false, duration_ms: 4200 }).unwrap();
        }
        let name = make(&deck, &c).unwrap();
        std::fs::copy(path_of(&deck, c.id, &name).unwrap(), out).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
