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

## The model-designed report ("Design with AI")

The standard report above is drawn by fixed code. **Design with AI** (Plan, or automatically at the end of a check)
lets Claude (Sonnet 5.5) decide the report's layout and wording. Pipeline, in `crates/bridge/src/report_ai.rs`
and `Service::report_ai`:

1. `facts` gathers everything the model may use as JSON: counts, findings (id, severity, who rated it, text,
   source, short quote) and five ready-made data series (`severity`, `sources`, `tools`, `tool_outcomes`,
   `tool_seconds`).
2. The model answers with a **spec**, not HTML: title, subtitle and 4 to 9 sections of kind `text`, `callout`, `chart`
   (donut, bar, stacked, column, each bound to a series), `findings` or `table`.
3. `check` rejects a spec that names an unknown chart or series, draws a chart for an empty series, cites a finding
   that does not exist (`[F9]`) or writes a number that is not in the facts (counts, ids, quoted text and the
   percentage shares of each series are allowed). The model gets the list of problems and one more try.
4. `render` draws the page. Words are escaped; chart numbers come from the facts, never from the spec.
5. The model is shown page 1 as an image and may revise the spec once; a revision is used only if it passes `check`.
6. `score` rates the result 0 to 100 from plain checks (summary first and short, findings listed, two charts when
   there is data, at most 8 pages, says how sure it is, no problems left) and appends it to
   `outputs/reports/scores.jsonl`. If the model never delivers a usable spec, the standard report is made and the
   fallback is logged with the problems.

First real run (2 Dec 2026, 3 findings, 3 steps): accepted at the first try, 2 charts, 2 pages, score 100, 16 s.

### Local models

The same pipeline runs on Qwen or Inkling (the runner chosen in the right bar). Differences:

* The server enforces the spec's JSON schema while the model writes (`response_format` `json_schema`, strict), so the
  reply is always parseable and every field is present (a field that does not apply is the empty string). Claude
  cannot be constrained this way; it relies on the checks and the retry.
* Nothing leaves the computer, so it is allowed for engagements and in Offline mode.
* The look-at-page-1 step sends the page image to the local model's vision projector.

Measurements for a local model are in `docs/research/` (method, raw runs, results). Wording used there: the model
*designs* the report, a validator *checks* it, Phantom *draws* it. The model does not draw the charts.

### How it improves, and why it is not "training"

No model is trained here. Fine-tuning needs a dataset of good reports we do not have, and the local GPU is already
filled by one Qwen or Inkling at a time. What does improve it, with no extra disk space:

* **Your ratings.** Thumbs up on a report in Outputs saves its spec to `outputs/report-examples/` (newest ten kept);
  the two newest are shown to the model as style examples in the next request. Thumbs down is only logged.
* **The score log.** `scores.jsonl` makes a change measurable: change the prompt or the checks, run the same data,
  compare scores.
* **The repair loop and the look-at-your-own-page pass** (steps 3 and 5) fix most mistakes inside one run.

If a dataset of good reports is collected later (your rated specs are exactly that), it could be used to fine-tune
a small local model so the report can be made without sending facts out. That is a separate project.

### Privacy

The model-designed report sends the recorded facts (findings, quotes, command names, the target address) to Claude.
It is refused for engagements and in Offline mode (`must_stay_local`); the standard report never leaves the machine.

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
| `crates/bridge/src/report_ai.rs` | facts, spec, checks, drawing, score, style examples |
| `crates/core/src/store.rs` | `severity`, `severity_by` on findings; `set_severity` |
| `crates/service/src/lib.rs` | commands `report_pdf`, `report_ai`, `rate_report`, `reports`, `open_report`, `set_severity` |
| `ui/src/components/Outputs.tsx` | the Outputs list in the right bar |
| `ui/src/components/studio/InvestigationTab.tsx` | the button, the severity selector |

## Try it

```
CTFDECK_DEMO_OUT=/tmp/demo.pdf cargo test -p deck-bridge demo_report -- --ignored
pdftoppm -r 60 -png /tmp/demo.pdf /tmp/pg
```

builds a filled demo report. Tests: `cargo test -p deck-bridge report`. With the real Claude login: `CTFDECK_DEMO_OUT=/tmp/ai.pdf cargo test -p deck-service real_model_report -- --ignored --nocapture`.

## Needs and limits

* Needs `weasyprint` and `bwrap` (`sudo apt install weasyprint bubblewrap`). Without WeasyPrint the button reports
  that, nothing else breaks.
* Linux only for now (bubblewrap, `xdg-open`). A Windows build needs another isolation and a viewer call.
* Not yet: your own logo and report title, a table of contents, the page-by-page timeline chart, severity from
  CVSS, a Markdown export of the same data, signing or hashing the PDF. These are open to design.
