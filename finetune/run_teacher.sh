#!/bin/sh
# Teacher traces (Haiku) on the training families, and Claude reference scores on the held-out families.
cd "$(dirname "$0")"
python3 collect.py --tasks data/train_tasks.jsonl --backend claude --model claude-haiku-5-5 --out data/teacher_haiku_train.jsonl
python3 collect.py --tasks data/held_out_tasks.jsonl --backend claude --model claude-haiku-5-5 --out data/ref_haiku_held_out.jsonl
python3 collect.py --tasks data/held_out_tasks.jsonl --backend claude --model claude-sonnet-5-5 --out data/ref_sonnet_held_out.jsonl
