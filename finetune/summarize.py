#!/usr/bin/env python3
"""Pass rate per family and overall, with counts, from one or more result files.  python3 summarize.py data/ref_*.jsonl"""
import json
import sys
from collections import defaultdict

for path in sys.argv[1:]:
    rows = [json.loads(l) for l in open(path) if l.strip()]
    per = defaultdict(lambda: [0, 0])
    for r in rows:
        per[r["family"]][0] += bool(r["correct"])
        per[r["family"]][1] += 1
    total = sum(v[0] for v in per.values()), sum(v[1] for v in per.values())
    cells = ", ".join(f"{k} {v[0]}/{v[1]}" for k, v in sorted(per.items()))
    print(f"{path}: {total[0]}/{total[1]} ({100 * total[0] / max(total[1], 1):.0f}%)  [{cells}]")
