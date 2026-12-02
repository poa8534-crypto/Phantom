#!/bin/sh
# A separate Python environment for training: PyTorch for AMD ROCm plus the usual LoRA libraries.
set -eu
# /tmp is a small RAM disk here; the 6 GB PyTorch wheel goes through the real disk.
mkdir -p "$HOME/.cache/ft-tmp"
export TMPDIR="$HOME/.cache/ft-tmp" PIP_CACHE_DIR="$HOME/.cache/ft-pip"
V="$HOME/.local/opt/ft-venv"
python3 -m venv "$V"
"$V/bin/pip" install --upgrade pip
"$V/bin/pip" install torch --index-url https://download.pytorch.org/whl/rocm7.2
"$V/bin/pip" install transformers peft trl datasets accelerate
"$V/bin/python" -c "import torch;print('torch',torch.__version__,'hip',torch.version.hip,'gpu',torch.cuda.is_available())"
