#!/bin/sh
# Tool-use tier: wait for the teacher traces, then (when the machine is free) evaluate untuned and tuned small models WITH the code tool.
cd "$(dirname "$0")"
export HF_HOME=$HOME/.cache/hf TMPDIR=$HOME/.cache/ft-tmp
PY=$HOME/.local/opt/ft-venv/bin/python
while pgrep -f "[c]ollect_tools.py" >/dev/null; do sleep 30; done
python3 - <<'P'
import json
seen=set(); n=0
with open("data/sft_tools.jsonl","w") as o:
    for l in open("data/tools_haiku_train.jsonl"):
        r=json.loads(l)
        if r["correct"] and not r["error"] and r["id"] not in seen and len(r["messages"])>=4:
            seen.add(r["id"]); n+=1; o.write(json.dumps({"id":r["id"],"family":r["family"],"messages":r["messages"]})+"\n")
print("kept",n)
P
B=Qwen/Qwen2.5-1.5B-Instruct  # max 2.5B: 4B ran out of the 16 GB card while training
export PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
$PY eval_tools.py --base $B --tasks data/held_out_tasks.jsonl --out data/tools_base_1.5b_held_out.jsonl
$PY train_lora.py --base $B --data data/sft_tools.jsonl --out data/lora_tools_1.5b
$PY eval_tools.py --base $B --adapter data/lora_tools_1.5b --tasks data/held_out_tasks.jsonl --out data/tools_tuned_1.5b_held_out.jsonl
echo tools tier done
