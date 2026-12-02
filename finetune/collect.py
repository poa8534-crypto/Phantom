#!/usr/bin/env python3
"""Ask a model to solve generated tasks and score each answer by whether it contains the known flag.

Backends: `claude` (the Claude Code login, no tools, like the app) or `openai` (a local llama.cpp server, e.g.
Inkling on 8137). One JSON line per attempt is appended to --out, so a run can be resumed and the raw answers are kept.

    python3 collect.py --tasks train_tasks.jsonl --backend claude --model claude-haiku-5-5 --out teacher_haiku.jsonl
    python3 collect.py --tasks held_out_tasks.jsonl --backend openai --url http://127.0.0.1:8137/v1 --out base_inkling.jsonl
"""
import argparse
import json
import os
import subprocess
import time
import urllib.request

SYSTEM = ("You are a careful CTF assistant on an authorised practice challenge. Work out the answer step by step in a few "
          "short lines, showing how you decoded it, then finish with one line: FLAG: <the flag>. Do not guess: if you "
          "cannot decode it, say so.")


def ask_claude(model, prompt):
    cmd = ["claude", "-p", "--safe-mode", "--tools", "", "--strict-mcp-config", "--no-session-persistence",
           "--model", model, "--system-prompt", SYSTEM]
    out = subprocess.run(cmd, input=prompt, capture_output=True, text=True, timeout=300, cwd="/tmp")
    return out.stdout.strip()


def ask_openai(url, model, prompt, key):
    body = json.dumps({"model": model, "max_tokens": 4096, "temperature": 0.2,
                       "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": prompt}]}).encode()
    req = urllib.request.Request(url.rstrip("/") + "/chat/completions", body, {"Content-Type": "application/json", "Authorization": f"Bearer {key}"})
    with urllib.request.urlopen(req, timeout=1800) as r:
        msg = json.load(r)["choices"][0]["message"]
    return (msg.get("content") or "").strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tasks", required=True)
    ap.add_argument("--backend", choices=["claude", "openai"], required=True)
    ap.add_argument("--model", default="claude-haiku-5-5")
    ap.add_argument("--url", default="http://127.0.0.1:8137/v1")
    ap.add_argument("--key-file", default=os.path.expanduser("~/inkling/home/api-key"))
    ap.add_argument("--out", required=True)
    ap.add_argument("--limit", type=int, default=0)
    a = ap.parse_args()
    done = set()
    if os.path.exists(a.out):
        done = {json.loads(l)["id"] for l in open(a.out) if l.strip()}
    key = open(a.key_file).read().strip() if a.backend == "openai" and os.path.exists(a.key_file) else ""
    tasks = [json.loads(l) for l in open(a.tasks) if l.strip()]
    if a.limit:
        tasks = tasks[: a.limit]
    with open(a.out, "a") as out:
        for t in tasks:
            if t["id"] in done:
                continue
            prompt = f"{t['statement']}\n\n{t['question']}"
            started = time.time()
            try:
                answer = ask_claude(a.model, prompt) if a.backend == "claude" else ask_openai(a.url, a.model, prompt, key)
                err = None
            except Exception as e:  # noqa: BLE001 - a failed call is a recorded failure, not a crash
                answer, err = "", str(e)[:200]
            rec = {"id": t["id"], "family": t["family"], "split": t["split"], "model": a.model if a.backend == "claude" else "local:" + a.model,
                   "prompt": prompt, "response": answer, "correct": t["flag"] in answer, "seconds": round(time.time() - started, 1), "error": err}
            out.write(json.dumps(rec) + "\n")
            out.flush()
            print(t["id"], "OK" if rec["correct"] else "WRONG", rec["seconds"], flush=True)


if __name__ == "__main__":
    main()
