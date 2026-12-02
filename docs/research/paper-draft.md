# DRAFT, NOT FOR CITATION: every number below is a placeholder until copied from results.md

## Working title

Local models can design checked, chart-bearing security reports: constrained decoding, a fact validator and a
deterministic renderer

## Abstract (to write after the results are in)

Problem: a small local LLM given only a plain way to produce a PDF writes text and no charts, or writes pages that
state numbers nobody recorded. Approach: let the model design the report as a small structured spec; constrain its
decoding to a schema; check the spec against the recorded facts; draw the page and charts from the facts. Evidence:
five conditions, eight fixtures, N runs on one 17.8 GB quantised model. Result: TBD from `results.md`.

## 1 Introduction

* Reporting is the part of a security workflow where fabricated detail does the most damage.
* Constraint: the model must run locally (private target data), on one consumer GPU.
* What the system does not do: the model does not draw charts or compute figures; it chooses structure and wording.

## 2 System (Phantom)

* Recorded facts: findings with source and verbatim quote, runs, flags, permission record. Severity is `unrated`
  until a model estimate or the user's rating; a user rating is never overwritten.
* The spec language: sections `text`, `callout`, `chart` (donut, bar, stacked, column over five named series),
  `findings`, `table`.
* Checks: chart/series pairs, empty series, section count, citations, every number traceable to the facts.
* Drawing: escaped text, inline SVG, WeasyPrint in a no-network bubblewrap sandbox.

## 3 Method: five conditions (A to E), see README.md

## 4 Setup, fixtures and metrics, see README.md

## 5 Results

(Paste the tables of `results.md`. Describe only what they show.)

## 6 A failure found by measuring

Schema-constrained decoding produced an empty `sections` array, which the schema allowed; the model took the
shortest valid answer. A minimum item count fixed it. Retry feedback cannot help if the constraint itself admits the
bad answer. (From the pilot; re-check on the full run.)

## 7 Limitations

See "Threats to validity" in README.md. Add: no human quality ratings; one model; invented fixtures; strict
fabrication yardstick; small n.

## 8 What was not done

No training or fine-tuning. User thumbs-ups are stored as retrieved style examples, which is few-shot prompting, not
training. If a dataset of rated reports is collected, fine-tuning a small model is future work.

## Reproducibility

Code, fixtures, raw replies (first 3000 characters of each) and the aggregate script are in `docs/research/` and
`crates/`; commands in README.md.
