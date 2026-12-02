#!/bin/sh
# Untuned small models on the held-out families and on a fresh sample of the training families.
cd "$(dirname "$0")"
export HF_HOME=$HOME/.cache/hf TMPDIR=$HOME/.cache/ft-tmp
PY=$HOME/.local/opt/ft-venv/bin/python
for base in Qwen/Qwen2.5-1.5B-Instruct Qwen/Qwen3-4B-Instruct-2507; do
  tag=$(echo "$base" | tr '/' '_')
  $PY eval_model.py --base "$base" --tasks data/held_out_tasks.jsonl --out "data/base_${tag}_held_out.jsonl"
  $PY eval_model.py --base "$base" --tasks data/dev_tasks.jsonl --out "data/base_${tag}_dev.jsonl"
done
