#!/usr/bin/env python3
"""LoRA fine-tuning of a small causal LM on data/sft.jsonl. Plain PyTorch + peft, no trainer framework.

    ~/.local/opt/ft-venv/bin/python train_lora.py --base Qwen/Qwen2.5-1.5B-Instruct --out data/lora-1.5b --epochs 3

Needs the GPU free (stop Inkling and Qwen first: pkill -x llama-server). For AMD cards set
HSA_OVERRIDE_GFX_VERSION=11.0.0 if the card is not recognised.
"""
import argparse
import json
import random
import time

import torch
from peft import LoraConfig, get_peft_model
from transformers import AutoModelForCausalLM, AutoTokenizer


def encode(tok, messages, limit):
    """Loss only on assistant turns (all of them for tool-use conversations)."""
    ids, labels, pos = [], [], 0
    for i, m in enumerate(messages):
        if m["role"] != "assistant":
            continue
        prompt = tok.apply_chat_template(messages[:i], tokenize=False, add_generation_prompt=True)
        assert prompt.startswith(prompt[:pos]) and len(prompt) >= pos
        ctx = tok(prompt[pos:], add_special_tokens=False)["input_ids"]
        ans = tok(m["content"] + tok.eos_token, add_special_tokens=False)["input_ids"]
        ids += ctx + ans
        labels += [-100] * len(ctx) + ans
        pos = len(prompt) + len(m["content"]) + len(tok.eos_token)
    return ids[:limit], labels[:limit]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--data", default="data/sft.jsonl")
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--lr", type=float, default=2e-4)
    ap.add_argument("--micro", type=int, default=4)
    ap.add_argument("--accum", type=int, default=4)
    ap.add_argument("--rank", type=int, default=16)
    ap.add_argument("--limit", type=int, default=1024)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--targets", default="all-linear", help="all-linear, or a comma list such as q_proj,k_proj,v_proj,o_proj (use this for mixture-of-experts models: their experts are not plain linear layers)")
    a = ap.parse_args()
    random.seed(a.seed)
    torch.manual_seed(a.seed)
    tok = AutoTokenizer.from_pretrained(a.base)
    model = AutoModelForCausalLM.from_pretrained(a.base, torch_dtype=torch.bfloat16).cuda()
    model.gradient_checkpointing_enable()
    model.enable_input_require_grads()
    model = get_peft_model(model, LoraConfig(r=a.rank, lora_alpha=2 * a.rank, lora_dropout=0.05, target_modules=("all-linear" if a.targets == "all-linear" else a.targets.split(",")), task_type="CAUSAL_LM"))
    model.print_trainable_parameters()
    rows = [json.loads(l) for l in open(a.data) if l.strip()]
    data = [encode(tok, r["messages"], a.limit) for r in rows]
    opt = torch.optim.AdamW([p for p in model.parameters() if p.requires_grad], lr=a.lr, weight_decay=0.0)
    steps = a.epochs * (len(data) // (a.micro * a.accum) or 1)
    sched = torch.optim.lr_scheduler.LambdaLR(opt, lambda s: min(1.0, (s + 1) / 5) * max(0.05, 1 - s / max(steps, 1)))
    model.train()
    tokens = sum(len(x[0]) for x in data) * a.epochs
    started, step = time.time(), 0
    for epoch in range(a.epochs):
        random.shuffle(data)
        for i in range(0, len(data) - a.micro * a.accum + 1, a.micro * a.accum):
            total = 0.0
            for j in range(a.accum):
                batch = data[i + j * a.micro: i + (j + 1) * a.micro]
                width = max(len(x[0]) for x in batch)
                ids = torch.tensor([x[0] + [tok.pad_token_id] * (width - len(x[0])) for x in batch]).cuda()
                lab = torch.tensor([x[1] + [-100] * (width - len(x[1])) for x in batch]).cuda()
                att = torch.tensor([[1] * len(x[0]) + [0] * (width - len(x[0])) for x in batch]).cuda()
                loss = model(input_ids=ids, attention_mask=att, labels=lab).loss / a.accum
                loss.backward()
                total += loss.item()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step()
            sched.step()
            opt.zero_grad()
            step += 1
            print(f"epoch {epoch + 1} step {step}/{steps} loss {total:.4f} {time.time() - started:.0f}s", flush=True)
    model.save_pretrained(a.out)
    json.dump({"base": a.base, "examples": len(data), "epochs": a.epochs, "lr": a.lr, "rank": a.rank, "seconds": round(time.time() - started), "tokens_per_second": round(tokens / max(time.time() - started, 1)), "targets": a.targets,
               "peak_gpu_gb": round(torch.cuda.max_memory_allocated() / 1e9, 2)}, open(a.out + "/train_info.json", "w"))


if __name__ == "__main__":
    main()
