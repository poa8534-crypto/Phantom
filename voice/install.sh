#!/bin/sh
# Set up local voice for CTFDeck: speech-to-text and text-to-speech on this computer.
# No sudo and no apt: it uses a private Python environment under your home folder.
# Downloads about 1.2 GB the first time (packages and three voice and listening models). Safe to run again.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
env="${CTFDECK_VOICE_ENV:-$HOME/.local/opt/ctfdeck-voice}"
data="${CTFDECK_VOICE_DIR:-$HOME/.local/share/ctfdeck/voice}"
stt="${CTFDECK_STT_MODEL:-small.en}"
voice="${CTFDECK_VOICE:-en_US-lessac-medium}"

for tool in pw-record pw-play pw-dump wpctl; do
    command -v "$tool" >/dev/null || {
        echo "PipeWire's $tool is needed for the microphone and speaker." >&2
        exit 1
    }
done

python3 -m venv "$env"
# The versions this was tested with. Newer ones may change the interfaces the worker uses.
"$env/bin/pip" install faster-whisper==1.2.1 piper-tts==1.8.0 kokoro-onnx==0.4.7

mkdir -p "$data/whisper" "$data/piper" "$data/kokoro"
"$env/bin/python" -m piper.download_voices "$voice" --download-dir "$data/piper"
"$env/bin/python" -c "from faster_whisper.utils import download_model; download_model('$stt', cache_dir='$data/whisper')"

# Kokoro: the main voice (about 350 MB). Piper above stays as the fallback.
kokoro_url="https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0"
for f in kokoro-v1.0.onnx voices-v1.0.bin; do
    [ -s "$data/kokoro/$f" ] || curl -fSL --retry 3 -o "$data/kokoro/$f" "$kokoro_url/$f"
done

echo
echo "Checking the whole chain (a sentence is made, heard and written down):"
"$env/bin/python" "$here/worker.py" --selftest
