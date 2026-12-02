#!/usr/bin/env python3
"""Keep only teacher answers that were verified correct, and write chat-format training examples.

    python3 make_sft.py data/teacher_haiku_train.jsonl > data/sft.jsonl
"""
import json
import sys

from collect import SYSTEM

seen = set()
for line in open(sys.argv[1]):
    r = json.loads(line)
    # Verified by the known flag, a single FLAG line at the end, no tool or web talk, and each task once.
    if not r["correct"] or r["id"] in seen or r["error"]:
        continue
    text = r["response"].strip()
    if not text.splitlines()[-1].startswith("FLAG:") or len(text) > 1500:
        continue
    seen.add(r["id"])
    print(json.dumps({"id": r["id"], "family": r["family"], "messages": [
        {"role": "system", "content": SYSTEM}, {"role": "user", "content": r["prompt"]}, {"role": "assistant", "content": text}]}))
