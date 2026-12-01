#!/bin/sh
# Set up local voice for CTFDeck: speech-to-text and text-to-speech on this computer.
# No sudo and no apt: it uses a private Python environment under your home folder.
# Downloads about 700 MB the first time (packages and two models). Safe to run again.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
env="${CTFDECK_VOICE_ENV:-$HOME/.local/opt/ctfdeck-voice}"
data="${CTFDECK_VOICE_DIR:-$HOME/.local/share/ctfdeck/voice}"
stt="${CTFDECK_STT_MODEL:-small.en}"
voice="${CTFDECK_VOICE:-en_US-lessac-medium}"

command -v pw-record >/dev/null && command -v pw-play >/dev/null || {
    echo "PipeWire's pw-record and pw-play are needed for the microphone and speaker." >&2
    exit 1
}

python3 -m venv "$env"
"$env/bin/pip" install faster-whisper piper-tts

mkdir -p "$data/whisper" "$data/piper"
"$env/bin/python" -m piper.download_voices "$voice" --download-dir "$data/piper"
"$env/bin/python" -c "from faster_whisper.utils import download_model; download_model('$stt', cache_dir='$data/whisper')"

echo
echo "Checking the whole chain (a sentence is made, heard and written down):"
"$env/bin/python" "$here/worker.py" --selftest
