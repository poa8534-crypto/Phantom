#!/bin/sh
# Qwen3.8-27B on the llama.cpp build that Inkling installed. 127.0.0.1 only.
set -eu
B="$HOME/inkling"
L="$B/llama/llama-b12847"
M="$B/models/qwen"
export LD_LIBRARY_PATH="$L"
# Default to 16k context: 32k spills out of 16 GB VRAM (32 -> 11 tok/s).
exec "$L/llama-server" -m "$M/Qwen3.8-27B-UD-Q3_K_XL.gguf" --mmproj "$M/mmproj-F16.gguf" \
    --alias qwen --host 127.0.0.1 --port 8138 --api-key-file "$B/home/api-key" \
    --jinja -c "${QWEN_CTX:-16384}" --parallel 1 \
    --reasoning-budget 1024 --reasoning-budget-message " I have thought enough; answer now." "$@"
