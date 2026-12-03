#!/usr/bin/env python3
"""Teacher traces with a code tool: Claude solves tasks using tools.solve; only runs whose final answer holds the known flag are kept.

    python3 collect_tools.py --tasks data/train_tasks.jsonl --model claude-haiku-5-5 --out data/tools_haiku_train.jsonl
"""
import argparse
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor

from tools import solve


def claude_ask(model):
    def ask(msgs):
        system = msgs[0]["content"]
        convo = "\n\n".join(("USER: " if m["role"] == "user" else "ASSISTANT: ") + m["content"] for m in msgs[1:])
        prompt = convo + "\n\nASSISTANT:" if len(msgs) > 2 else msgs[1]["content"]
        cmd = ["claude", "-p", "--safe-mode", "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--model", model, "--system-prompt", system]
        return subprocess.run(cmd, input=prompt, capture_output=True, text=True, timeout=300, cwd="/tmp").stdout
    return ask


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tasks", required=True)
    ap.add_argument("--model", default="claude-haiku-5-5")
    ap.add_argument("--out", required=True)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--limit", type=int, default=0)
    a = ap.parse_args()
    done = {json.loads(l)["id"] for l in open(a.out)} if os.path.exists(a.out) else set()
    tasks = [json.loads(l) for l in open(a.tasks) if l.strip() and json.loads(l)["id"] not in done]
    if a.limit:
        tasks = tasks[: a.limit]
    ask = claude_ask(a.model)

    def one(t):
        try:
            msgs, last = solve(ask, f"{t['statement']}\n\n{t['question']}")
            return {"id": t["id"], "family": t["family"], "split": t["split"], "messages": msgs, "correct": t["flag"] in last, "error": None}
        except Exception as e:  # noqa: BLE001
            return {"id": t["id"], "family": t["family"], "split": t["split"], "messages": [], "correct": False, "error": str(e)[:200]}

    with open(a.out, "a") as out, ThreadPoolExecutor(a.workers) as ex:
        for r in ex.map(one, tasks):
            out.write(json.dumps(r) + "\n")
            out.flush()
            print(r["id"], "OK" if r["correct"] else "WRONG", len(r["messages"]), flush=True)


if __name__ == "__main__":
    main()
