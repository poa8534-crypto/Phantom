# Measuring model-designed PDF reports on a local LLM

What this folder is: the method, the raw runs and the results for one question: **can a small local model be made
to produce a good security-report PDF (charts, tables, a readable summary) without making things up, and which parts
of our pipeline are responsible?**

Status: the harness is built and a pilot has run (`pilot.jsonl`, 1 fixture, 1 run per condition, from before a bug
was fixed; see "Pilot"). The full run writes `runs.jsonl`; `results.md` is generated from it by `aggregate.py`.
Nothing in `paper-draft.md` is a result until it is copied from `results.md`.

## What is claimed, and what is not

* Claimed: the model **designs** a report (which sections, which chart for which data, the words), a validator
  **checks** the design against the recorded facts, and Phantom **draws** the page and the charts from those facts.
* Not claimed: that the model draws charts or computes their numbers. It does not; chart numbers come from the
  recorded data. Condition A below tests what happens when the model is asked to draw them itself.
* Not claimed: training or fine-tuning. Nothing was trained. The pieces are a prompt, constrained decoding, a
  validator, a retry, and optionally a look at the rendered page.

## Pipeline conditions

| | Condition | What changes |
|---|---|---|
| A | `baseline_html` | The model writes the whole HTML page with inline SVG charts itself ("before"). Rendered by the same sandboxed WeasyPrint. |
| B | `spec_plain` | The model writes a JSON spec of the report; no schema, no retry. A program checks it and draws it. |
| C | `spec_schema` | B plus schema-constrained decoding (the llama.cpp server enforces a JSON schema while the model writes). |
| D | `spec_schema_repair` | C plus one retry in which the model is told exactly what was wrong. |
| E | `full_pipeline` | D plus the model is shown page 1 of its own rendered report and may revise once (the production path, `Service::report_ai`). |

Code: `crates/bridge/src/report_ai.rs` (facts, schema, checks, drawing, score), `crates/service/src/lib.rs`
(`design`, `report_ai`), `crates/service/src/research.rs` (this harness).

## Fixtures

Eight synthetic fact sets (`research.rs::fixtures`), chosen to stress different things: `empty` (nothing found),
`all_unrated`, `many_mixed` (14 findings, 12 runs, some failed), `single_tool`, `mostly_failed`, `long_quotes`,
`injection` (markup and an instruction aimed at the model inside findings), `flags_present`. They are invented, not
real engagements.

## Metrics, exactly as computed

For every run one JSON line is written to `runs.jsonl`.

* **output usable** (`json_ok`): A: a complete `<html>...</html>` page could be cut out of the reply. B to E: the
  reply parsed as JSON.
* **passes every check** (`valid_final`, B to E): after at most one retry (D, E) the spec passed `check`: it names
  only real chart types and series, uses a chart only for a series that has data, has 3 to 9 sections, cites only
  findings that exist (`[F3]`), and every number in its words occurs in the facts (counts, ids, quoted text, or the
  percentage share of a series).
* **clean on first try** (`first_clean`): the first reply already passed.
* **fabricated numbers** (`fabricated_first`): in the *first* reply, the count of numbers (and citations) that could
  not be traced to the facts. For A the count is taken on the visible text of the page, with tags removed.
  Caveat: this yardstick also flags arithmetic that is correct but not in the facts as given (a share the model
  worked out itself). It is strict on purpose; a manual audit of flagged numbers is part of the write-up.
* **charts per report**: chart sections in the spec (B to E) or `<svg` elements on the page (A).
* **seconds**: wall time of the whole condition for that run.
* E additionally records `score` (0 to 100, from plain checks), pages, and whether the model's look at its own page
  changed the design.

Runs: 2 per fixture and condition for the first full pass. Temperature is the server's (0.6). No run is dropped; a
run that errors is listed separately by the aggregate script.

## Setup (recorded, 2 Dec 2026)

* Model: Inkling-2-Mini-Unbound-v3, GGUF `Q4_K_M` (17.8 GB file) with its vision projector `mmproj Q8_0`, served by
  llama.cpp build 12847 (commit e18d1b215), context 32768, `--parallel 1`, temperature 0.6, `top_p` 1.0,
  `reasoning_effort` 0.9 and a reasoning budget of 4096 tokens.
* Hardware: Intel Core i5-14400F, 31 GB RAM, AMD Radeon RX 7700/7800 XT class GPU (Navi 32), about 17 GB VRAM
  reported, Kali Linux rolling.
* Renderer: WeasyPrint 70.0 in a bubblewrap sandbox with no network.
* The app caps a local reply at 4096 output tokens. This matters for A: see the pilot.

## Reproduce

```
cd ~/ctfdeck
CTFDECK_RESEARCH_OUT=$PWD/docs/research/runs.jsonl CTFDECK_RESEARCH_RUNS=2 \
  cargo test --release -p deck-service report_research -- --ignored --nocapture
python3 docs/research/aggregate.py docs/research/runs.jsonl > docs/research/results.md
```

`CTFDECK_RESEARCH_MODEL` (`inkling` or `qwen`; only one fits in video memory at a time), `CTFDECK_RESEARCH_FIXTURES`
and `CTFDECK_RESEARCH_CONDITIONS` take comma lists. One fixture, one run of each condition takes about 12 minutes.

## Pilot (`pilot.jsonl`)

One fixture (`all_unrated`), one run per condition, before the schema fix below.

* A: 311 s and no complete page: the reply ran into the 4096-token cap in the CSS and never reached `</html>`.
* B: valid JSON, but one number (67) that is not in the facts.
* C: valid JSON, **zero sections**. The schema allowed an empty `sections` array and the constrained model took
  that shortest valid answer. Fix: `minItems: 3` in the schema (test
  `the_schema_cannot_be_satisfied_by_an_empty_report`). This is the kind of finding the harness exists to produce.
* D: same empty answer twice, because the retry feedback was also constrained to the broken schema.
* E: passed on the first attempt (it was run through the production path, which then had its own look-at-the-page
  pass): score 100, 3 pages, revised after looking, 160 s.

The pilot says nothing about rates; it is one fixture and one run.

## Threats to validity (to be stated in any paper)

* One local model, one quantisation, one machine; no other model families.
* Eight invented fixtures, written by the same person who wrote the validator. The validator measures
  traceability and structure, not whether a report is *good*; nobody has rated report quality yet.
* The fabricated-number yardstick is strict and also flags correct derived numbers.
* A is judged under the app's output cap (4096 tokens); a larger cap could change it.
* Two runs per cell is too few for confidence intervals; differences of a few points are noise.
* The "look at the page" step in E sees a low-resolution image of page 1 only.
