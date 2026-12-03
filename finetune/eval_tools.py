#!/usr/bin/env python3
"""Like eval_model.py but the model may use the Python tool (tools.solve). Right = the final answer contains the known flag.

    python eval_tools.py --base Qwen/Qwen2.5-1.5B-Instruct [--adapter data/lora_tools_1.5b] --tasks data/held_out_tasks.jsonl --out data/tools_eval_x.jsonl
"""
import argparse
import json
import time

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

from tools import solve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--adapter")
    ap.add_argument("--tasks", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-new", type=int, default=400)
    a = ap.parse_args()
    tok = AutoTokenizer.from_pretrained(a.base)
    model = AutoModelForCausalLM.from_pretrained(a.base, torch_dtype=torch.bfloat16).cuda()
    if a.adapter:
        from peft import PeftModel
        model = PeftModel.from_pretrained(model, a.adapter)
    model.eval()

    def ask(msgs):
        prompt = tok.apply_chat_template(msgs, tokenize=False, add_generation_prompt=True)
        ids = tok(prompt, return_tensors="pt", add_special_tokens=False).to("cuda")
        with torch.no_grad():
            gen = model.generate(**ids, max_new_tokens=a.max_new, do_sample=False)
        return tok.decode(gen[0][ids["input_ids"].shape[1]:], skip_special_tokens=True)

    with open(a.out, "w") as out:
        for line in open(a.tasks):
            t = json.loads(line)
            started = time.time()
            try:
                msgs, last = solve(ask, f"{t['statement']}\n\n{t['question']}")
                err = None
            except Exception as e:  # noqa: BLE001
                msgs, last, err = [], "", str(e)[:200]
            rec = {"id": t["id"], "family": t["family"], "split": t["split"], "model": a.base + ("+lora" if a.adapter else "") + "+tools",
                   "messages": msgs, "response": last, "correct": t["flag"] in last, "seconds": round(time.time() - started, 1), "error": err}
            out.write(json.dumps(rec) + "\n")
            out.flush()
            print(t["id"], "OK" if rec["correct"] else "WRONG", flush=True)


if __name__ == "__main__":
    main()
