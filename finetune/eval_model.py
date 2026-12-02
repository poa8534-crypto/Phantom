#!/usr/bin/env python3
"""Score a (base or LoRA-tuned) small model on the held-out tasks: an answer is right if it contains the known flag.

    ~/.local/opt/ft-venv/bin/python eval_model.py --base Qwen/Qwen2.5-1.5B-Instruct [--adapter data/lora-1.5b] \
        --tasks data/held_out_tasks.jsonl --out data/eval_base_1.5b.jsonl
"""
import argparse
import json
import time

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

from collect import SYSTEM


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--adapter")
    ap.add_argument("--tasks", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-new", type=int, default=500)
    a = ap.parse_args()
    tok = AutoTokenizer.from_pretrained(a.base)
    model = AutoModelForCausalLM.from_pretrained(a.base, torch_dtype=torch.bfloat16).cuda()
    if a.adapter:
        from peft import PeftModel
        model = PeftModel.from_pretrained(model, a.adapter)
    model.eval()
    with open(a.out, "w") as out:
        for line in open(a.tasks):
            t = json.loads(line)
            prompt = tok.apply_chat_template([{"role": "system", "content": SYSTEM}, {"role": "user", "content": f"{t['statement']}\n\n{t['question']}"}],
                                             tokenize=False, add_generation_prompt=True)
            ids = tok(prompt, return_tensors="pt", add_special_tokens=False).to("cuda")
            started = time.time()
            with torch.no_grad():
                gen = model.generate(**ids, max_new_tokens=a.max_new, do_sample=False)
            answer = tok.decode(gen[0][ids["input_ids"].shape[1]:], skip_special_tokens=True)
            rec = {"id": t["id"], "family": t["family"], "split": t["split"], "model": a.base + ("+lora" if a.adapter else ""), "response": answer,
                   "correct": t["flag"] in answer, "seconds": round(time.time() - started, 1), "error": None}
            out.write(json.dumps(rec) + "\n")
            out.flush()
            print(t["id"], "OK" if rec["correct"] else "WRONG", flush=True)


if __name__ == "__main__":
    main()
