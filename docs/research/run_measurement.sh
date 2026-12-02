#!/bin/sh
# Waits for the fine-tuning pipeline (memory), starts the local Inkling server, then runs the full report measurement.
cd "$(dirname "$0")/../.."
while pgrep -f run_pipeline.sh >/dev/null || pgrep -f run_moe.sh >/dev/null; do sleep 60; done
if ! curl -s -m 3 http://127.0.0.1:8137/health | grep -q ok; then
  (setsid nohup "$HOME/inkling/bin/inkling-server" >/dev/null 2>&1 &)
  for i in $(seq 1 120); do curl -s -m 3 http://127.0.0.1:8137/health | grep -q ok && break; sleep 10; done
fi
export PATH="$HOME/.cargo/bin:$PATH"
CTFDECK_RESEARCH_OUT="$PWD/docs/research/runs.jsonl" CTFDECK_RESEARCH_RUNS=2 \
  cargo test --release -q -p deck-service report_research -- --ignored --nocapture
