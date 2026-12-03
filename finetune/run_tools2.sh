#!/bin/sh
# Round 2 of the tool tier: the 6 original training families plus 7 new ones (all different from the held-out families).
cd "$(dirname "$0")"
export HF_HOME=$HOME/.cache/hf TMPDIR=$HOME/.cache/ft-tmp PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
PY=$HOME/.local/opt/ft-venv/bin/python
while pgrep -f "[c]ollect_tools.py" >/dev/null; do sleep 30; done
python3 - <<'P'
import json
seen=set(); n=0
with open("data/sft_tools2.jsonl","w") as o:
    for f in ("data/tools_haiku_train.jsonl","data/tools_haiku_train_new.jsonl"):
        for l in open(f):
            r=json.loads(l)
            if r["correct"] and not r["error"] and r["id"] not in seen and len(r["messages"])>=4:
                seen.add(r["id"]); n+=1; o.write(json.dumps({"id":r["id"],"family":r["family"],"messages":r["messages"]})+"\n")
print("kept",n)
P
B=Qwen/Qwen2.5-1.5B-Instruct
$PY train_lora.py --base $B --data data/sft_tools2.jsonl --out data/lora_tools_1.5b_v2 --epochs 3
$PY eval_tools.py --base $B --adapter data/lora_tools_1.5b_v2 --tasks data/held_out_tasks.jsonl --out data/tools_tuned_1.5b_v2_held_out.jsonl
echo tools round 2 done
