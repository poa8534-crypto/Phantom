#!/usr/bin/env python3
"""Turn runs.jsonl (one JSON object per model run) into the tables of results.md. Standard library only.

    python3 aggregate.py runs.jsonl > results.md
"""
import json
import statistics
import sys
from collections import defaultdict

ORDER = ["baseline_html", "spec_plain", "spec_schema", "spec_schema_repair", "full_pipeline"]
NAMES = {
    "baseline_html": "A. model writes the HTML and SVG itself",
    "spec_plain": "B. model writes a spec, no schema, no retry",
    "spec_schema": "C. B + schema-constrained decoding",
    "spec_schema_repair": "D. C + one retry with the problems named",
    "full_pipeline": "E. D + model looks at page 1 and may revise",
}


def pct(n, d):
    return f"{100 * n / d:.0f}%" if d else "-"


def main(path):
    rows = [json.loads(l) for l in open(path) if l.strip()]
    errors = [r for r in rows if "error" in r]
    rows = [r for r in rows if "error" not in r]
    by = defaultdict(list)
    for r in rows:
        by[r["condition"]].append(r)
    models = sorted({r["model"] for r in rows})
    print(f"Runs: {len(rows)} ({len(errors)} errored and left out). Model(s): {', '.join(models)}.\n")
    print("| Condition | n | output usable | passes every check | valid JSON but failed our checks | clean on first try | runs with a fabricated number | mean fabricated numbers | charts per report | seconds |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for c in ORDER:
        rs = by.get(c)
        if not rs:
            continue
        n = len(rs)
        usable = sum(1 for r in rs if r["json_ok"])
        final = sum(1 for r in rs if r["valid_final"])
        first = sum(1 for r in rs if r["first_clean"])
        fab_runs = sum(1 for r in rs if r.get("fabricated_first", 0) > 0)
        fab = statistics.mean(r.get("fabricated_first", 0) for r in rs)
        charts = statistics.mean((r.get("charts") or 0) for r in rs)
        secs = statistics.mean(r["ms"] for r in rs) / 1000
        wrong_valid = sum(1 for r in rs if r["json_ok"] and not r["valid_final"]) if c != "baseline_html" else None
        wv = pct(wrong_valid, n) if wrong_valid is not None else "-"
        print(f"| {NAMES[c]} | {n} | {pct(usable, n)} | {pct(final, n)} | {wv} | {pct(first, n)} | {pct(fab_runs, n)} | {fab:.2f} | {charts:.1f} | {secs:.0f} |")
    print("\n\"output usable\": for A the page could be cut out of the reply, for the others the reply was valid JSON.")
    print("\"passes every check\" is defined only for B to E (A has no spec to check); for A the fabricated-number count is measured on the visible text of the page.\n")
    print("Per fixture, share of runs that pass every check (B to E):\n")
    fx = sorted({r["fixture"] for r in rows})
    print("| fixture | " + " | ".join(c for c in ORDER[1:]) + " |")
    print("|---|" + "---|" * (len(ORDER) - 1))
    for f in fx:
        cells = []
        for c in ORDER[1:]:
            rs = [r for r in rows if r["fixture"] == f and r["condition"] == c]
            cells.append(pct(sum(1 for r in rs if r["valid_final"]), len(rs)))
        print(f"| {f} | " + " | ".join(cells) + " |")
    if errors:
        print("\nErrored runs:", ", ".join(f"{e['fixture']}/{e['condition']}: {e['error'][:60]}" for e in errors))


main(sys.argv[1])
