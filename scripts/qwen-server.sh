#!/bin/sh
# Qwen3.8-27B on the llama.cpp build that Inkling installed. 127.0.0.1 only.
set -eu
B="$HOME/inkling"
L="$B/llama/llama-b12847"
M="$B/models/qwen"
export LD_LIBRARY_PATH="$L"
exec "$L/llama-server" -m "$M/Qwen3.8-27B-UD-Q3_K_XL.gguf" --mmproj "$M/mmproj-F16.gguf" \
    --alias qwen --host 127.0.0.1 --port 8138 --api-key-file "$B/home/api-key" \
    --jinja -c "${QWEN_CTX:-32768}" --parallel 1 "$@"
