# PDF reports in Phantom

Phantom turns what it recorded about a challenge or an engagement into a PDF with charts. This page explains
how, why it is built this way, what it guarantees and what it does not. Written 2 Dec 2026, from the code in
`crates/bridge/src/report.rs`.

## What you get

Press **Make PDF report** in Plan (or let a finished check do it for you). The file lands in
`~/.local/share/ctfdeck/outputs/reports/<challenge id>/report-YYYYMMDD-HHMMSS.pdf` and is listed under
**Outputs** in the right bar; a click opens it in the PDF viewer.

Contents, in order: cover; scope and authorisation (target, how you confirmed permission, hosts, until when);
summary tiles; a severity donut with percentages; where the findings came from (run, file, http, statement);
tools used; every finding, worst first, with its source and the exact quoted text that supports it; flags and their
states; every command that was run with its exit code and duration; a note on how the report was made.

## The pipeline

```
SQLite rows ──► html()  ──► one self-contained HTML page ──► WeasyPrint ──► PDF
 findings        escape every string                          inside bwrap, no network,
 runs            charts drawn as inline SVG                   only the reports folder writable
 verification    CSS for A4, page numbers
```

1. `report::html` reads findings, runs, flags and the permission record, and writes one HTML string. Nothing is
   fetched; there is no JavaScript.
2. `report::make` writes it to the reports folder, `report::convert` runs `weasyprint page.html out.pdf` under
   `bwrap` with the same arguments isolated tool runs use (`sandbox::command`: no network, no home folder, nothing
   writable but the folder) plus read-only `/etc/fonts` and `/usr/share/fonts`. The HTML is deleted afterwards.
3. The command `report_pdf` returns the file name; `reports` lists them; `open_report` runs `xdg-open`, only from
   this computer's own window (`local_paths`), never for a paired remote machine.

Cost on this machine (WeasyPrint 70.0): about 1.5 s for a report of a few pages, inside the sandbox.

## Why HTML and WeasyPrint

Checked on this machine, 2 Dec 2026:

| Option | Installed | Verdict |
|---|---|---|
| WeasyPrint (`/usr/bin/weasyprint`) | yes | Chosen. HTML and CSS paged media, inline SVG, page counters, no JS, one process, runs in bwrap. |
| Chromium / Chrome headless `--print-to-pdf` | yes | Works, but runs a whole browser with JavaScript and its own sandbox; heavier and harder to isolate. Kept as a possible fallback, not implemented. |
| LaTeX (`pdflatex`) | yes | Poor fit for charts and Unicode; escaping rules are easy to get wrong. |
| reportlab, wkhtmltopdf, typst, pandoc | no | Not installed. A hand-written PDF writer in Rust would need no dependency but would mean building layout, fonts and charts ourselves. |

Measured: with an `<img src="http://...">` in the page, WeasyPrint tried to fetch it ("Failed to load image ...
Connection refused" inside the sandbox). That is why the sandbox matters: even if escaping failed, the page could
not reach the network.

## Honesty rules (the part that matters most)

* **Only recorded facts are charted.** A finding exists only with a source and a quote copied from that source
  (`investigate::quoted` checks it). Counts and percentages come from those rows, nothing else.
* **Severity is never invented.** Findings start `unrated`. The analyst may estimate one (`severity_by = model`);
  you can overrule it from Plan (`severity_by = you`) and a later model run never overwrites your rating
  (`Store::set_severity`). The report says how many were estimated by the model and shows unrated findings as their
  own slice.
* **An empty chart says so** instead of drawing a ring (`donut`).
* The closing note states the report lists what was found, not what is absent.

## Security

* Every string from the target, tools or a model goes through `esc` (`& < > " '` and control characters). Test:
  `text_from_the_target_cannot_become_markup`; the end-to-end test checks a `<b>` in a finding appears escaped.
* The HTML is never opened in the app's own web view; it only goes to WeasyPrint.
* PDF names are validated (`path_of`): a plain `*.pdf` name inside the challenge's own folder, no slashes, no
  leading dot.
* Reports can contain target data; they stay in `~/.local/share/ctfdeck` (folder mode 0700) and are made only on a
  click or at the end of a check you started.
* The report is built from local data only. No part of it is sent to a model.

## Files

| File | Role |
|---|---|
| `crates/bridge/src/report.rs` | HTML, charts, sandboxed conversion, listing |
| `crates/core/src/store.rs` | `severity`, `severity_by` on findings; `set_severity` |
| `crates/service/src/lib.rs` | commands `report_pdf`, `reports`, `open_report`, `set_severity` |
| `ui/src/components/Outputs.tsx` | the Outputs list in the right bar |
| `ui/src/components/studio/InvestigationTab.tsx` | the button, the severity selector |

## Try it

```
CTFDECK_DEMO_OUT=/tmp/demo.pdf cargo test -p deck-bridge demo_report -- --ignored
pdftoppm -r 60 -png /tmp/demo.pdf /tmp/pg
```

builds a filled demo report. Tests: `cargo test -p deck-bridge report`.

## Needs and limits

* Needs `weasyprint` and `bwrap` (`sudo apt install weasyprint bubblewrap`). Without WeasyPrint the button reports
  that, nothing else breaks.
* Linux only for now (bubblewrap, `xdg-open`). A Windows build needs another isolation and a viewer call.
* Not yet: your own logo and report title, a table of contents, the page-by-page timeline chart, severity from
  CVSS, a Markdown export of the same data, signing or hashing the PDF. These are open to design.
