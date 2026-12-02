#!/usr/bin/env python3
"""Which experts of a mixture-of-experts model does each kind of task use?

Inkling 2 Mini was made by training 384 experts per layer and then keeping the 128 most used. This measures the same
thing for a small MoE on our tasks: for every layer, how often each expert is picked by the router (top-k), on the
training families versus the held-out families. Forward passes only, no training.

    ~/.local/opt/ft-venv/bin/python profile_experts.py --base ibm-granite/granite-3.1-3b-a800m-instruct --out data/experts_granite.json
"""
import argparse
import json

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

from collect import SYSTEM


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--train", default="data/train_tasks.jsonl")
    ap.add_argument("--held", default="data/held_out_tasks.jsonl")
    ap.add_argument("--n", type=int, default=60)
    a = ap.parse_args()
    tok = AutoTokenizer.from_pretrained(a.base)
    model = AutoModelForCausalLM.from_pretrained(a.base, dtype=torch.bfloat16).cuda().eval()
    cfg = model.config
    experts = getattr(cfg, "num_local_experts", None) or getattr(cfg, "num_experts")
    k = cfg.num_experts_per_tok
    result = {"base": a.base, "experts": experts, "top_k": k, "layers": cfg.num_hidden_layers, "sets": {}}
    for name, path in (("train", a.train), ("held_out", a.held)):
        counts = None
        tokens = 0
        for line in list(open(path))[: a.n]:
            t = json.loads(line)
            prompt = tok.apply_chat_template([{"role": "system", "content": SYSTEM}, {"role": "user", "content": f"{t['statement']}\n\n{t['question']}\n\nFLAG: {t['flag']}"}],
                                             tokenize=False)
            ids = tok(prompt, return_tensors="pt", add_special_tokens=False).to("cuda")
            with torch.no_grad():
                out = model(**ids, output_router_logits=True)
            logits = out.router_logits  # one (tokens, experts) tensor per layer
            if counts is None:
                counts = torch.zeros(len(logits), experts)
            for layer, lg in enumerate(logits):
                top = lg.float().topk(k, dim=-1).indices.reshape(-1).cpu()
                counts[layer] += torch.bincount(top, minlength=experts).float()
            tokens += ids["input_ids"].shape[1]
        share = counts / counts.sum(dim=1, keepdim=True)
        # how concentrated: the smallest number of experts that cover 80% of the picks in a layer
        cover = []
        for layer in range(share.shape[0]):
            s, _ = share[layer].sort(descending=True)
            cover.append(int((s.cumsum(0) < 0.8).sum().item()) + 1)
        result["sets"][name] = {"tokens": tokens, "share": share.tolist(), "experts_for_80_percent_per_layer": cover}
    # overlap of the most used experts between the two sets, per layer
    overlap = []
    for layer in range(result["layers"]):
        tops = [set(torch.tensor(result["sets"][n]["share"][layer]).topk(experts // 4).indices.tolist()) for n in ("train", "held_out")]
        overlap.append(len(tops[0] & tops[1]) / len(tops[0]))
    result["top_quarter_overlap_train_vs_held_out"] = overlap
    json.dump(result, open(a.out, "w"))
    print("layers", result["layers"], "experts", experts, "top_k", k)
    print("experts needed for 80% of picks, mean over layers: train %.1f held_out %.1f" % tuple(sum(result["sets"][n]["experts_for_80_percent_per_layer"]) / result["layers"] for n in ("train", "held_out")))
    print("overlap of the most-used quarter of experts, train vs held-out: %.2f" % (sum(overlap) / len(overlap)))


if __name__ == "__main__":
    main()
