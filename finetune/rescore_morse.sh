#!/bin/sh
# After the Morse wording fix: re-score only the Morse tasks and merge into the result files.
cd "$(dirname "$0")"
grep '"family": "morse"' data/held_out_tasks.jsonl > data/morse_tasks.jsonl
for m in haiku sonnet; do
  python3 collect.py --tasks data/morse_tasks.jsonl --backend claude --model claude-$m-5-5 --out data/ref_${m}_morse.jsonl
  python3 - "$m" <<'P'
import json,sys
m=sys.argv[1]; p=f"data/ref_{m}_held_out.jsonl"
new=[json.loads(l) for l in open(f"data/ref_{m}_morse.jsonl")]
old=[json.loads(l) for l in open(p) if json.loads(l)["family"]!="morse"]
open(p,"w").write("".join(json.dumps(r)+"\n" for r in old+new))
P
done
python3 summarize.py data/ref_*_held_out.jsonl > data/morse_rescore.txt
