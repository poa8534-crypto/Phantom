#!/bin/sh
# Waits for the teacher traces and the baselines, then trains and evaluates the LoRA models, one after another.
cd "$(dirname "$0")"
export HF_HOME=$HOME/.cache/hf TMPDIR=$HOME/.cache/ft-tmp
PY=$HOME/.local/opt/ft-venv/bin/python
while pgrep -f run_teacher.sh >/dev/null || pgrep -f run_baselines.sh >/dev/null; do sleep 30; done
python3 make_sft.py data/teacher_haiku_train.jsonl > data/sft.jsonl
echo "sft examples: $(wc -l < data/sft.jsonl)"
for base in Qwen/Qwen2.5-1.5B-Instruct Qwen/Qwen3-4B-Instruct-2507; do
  tag=$(echo "$base" | tr '/' '_')
  $PY train_lora.py --base "$base" --data data/sft.jsonl --out "data/lora_${tag}" --epochs 3
  $PY eval_model.py --base "$base" --adapter "data/lora_${tag}" --tasks data/held_out_tasks.jsonl --out "data/tuned_${tag}_held_out.jsonl"
  $PY eval_model.py --base "$base" --adapter "data/lora_${tag}" --tasks data/dev_tasks.jsonl --out "data/tuned_${tag}_dev.jsonl"
done
echo pipeline done
