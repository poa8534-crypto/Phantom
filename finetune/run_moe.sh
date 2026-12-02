#!/bin/sh
# The mixture-of-experts model (Granite 3.1 3B-A800M: 40 experts, 8 per token): baseline, expert profile, LoRA, evaluation.
cd "$(dirname "$0")"
export HF_HOME=$HOME/.cache/hf TMPDIR=$HOME/.cache/ft-tmp
PY=$HOME/.local/opt/ft-venv/bin/python
B=ibm-granite/granite-3.1-3b-a800m-instruct
while pgrep -f run_pipeline.sh >/dev/null; do sleep 30; done
$PY eval_model.py --base $B --tasks data/dev_tasks.jsonl --out data/base_granite_moe_dev.jsonl
$PY eval_model.py --base $B --tasks data/held_out_tasks.jsonl --out data/base_granite_moe_held_out.jsonl
$PY profile_experts.py --base $B --out data/experts_granite.json
$PY train_lora.py --base $B --data data/sft.jsonl --out data/lora_granite_moe --epochs 3 --targets q_proj,k_proj,v_proj,o_proj
$PY eval_model.py --base $B --adapter data/lora_granite_moe --tasks data/dev_tasks.jsonl --out data/tuned_granite_moe_dev.jsonl
$PY eval_model.py --base $B --adapter data/lora_granite_moe --tasks data/held_out_tasks.jsonl --out data/tuned_granite_moe_held_out.jsonl
echo moe done
