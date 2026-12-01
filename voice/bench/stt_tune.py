#!/usr/bin/env python3
"""Tuning session for listening accuracy, measured on YOUR voice and YOUR microphone.

    python voice/bench/stt_tune.py guided    # it says each sentence through the headset; after the beep you repeat it
    python voice/bench/stt_tune.py record    # or: you read the printed sentences once, in one go
    python voice/bench/stt_tune.py score     # tries each recogniser setting and reports the error rate

The recording stays on this computer in ~/.local/share/ctfdeck/voice/tuning/ and can be deleted
afterwards (`python voice/bench/stt_tune.py forget`). Nothing is sent anywhere.

Scoring cuts the recording into turns the way the app does (a pause shorter than about half a
second stays inside one turn), transcribes each turn with each setting, and compares the words
with what you were asked to read. Lower word error rate is better. Tool names are scored
separately, because they are the words an ordinary recogniser gets wrong.
"""

from __future__ import annotations

import re
import subprocess
import sys
import time
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import worker  # noqa: E402

FOLDER = worker.DATA / "tuning"
WAV = FOLDER / "session.wav"
GUIDED = FOLDER / "guided"
ADDRESS = "B0:38:E2:68:87:2A"  # the headset, when it is connected
SECONDS = 190

SENTENCES = [
    "Where should I start with this image?",
    "Run binwalk on the file and look for a hidden zip archive.",
    "Check the strings output for anything that looks like a flag.",
    "Open the pcap in tshark and follow the first TCP stream.",
    "The server header says Apache and the port is open.",
    "Try sqlmap on the login form, but only against the target in scope.",
    "The binary is an ELF and it is not stripped.",
    "Use exiftool to read the metadata and look at the comment field.",
    "That looks like an encoded string, decode it and tell me what you see.",
    "Is the stack canary enabled, and is the binary position independent?",
    "Crack this hash with john using the rockyou wordlist.",
    "Show me the decompiled main function.",
    "No, not that one. Go back and try the other file.",
    "Okay, approve that command and run it.",
    "Stop. Never mind, I will type it myself.",
]
TOOLS = ["binwalk", "tshark", "sqlmap", "exiftool", "john", "rockyou", "pcap", "elf", "strings", "stack", "canary", "decompiled"]


def words(text: str) -> list[str]:
    return re.sub(r"[^a-z0-9 ]", " ", text.lower().replace("-", " ")).split()


def edit_distance(a: list[str], b: list[str]) -> int:
    prev = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        cur = [i]
        for j, y in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (x != y)))
        prev = cur
    return prev[-1]


def record() -> None:
    FOLDER.mkdir(parents=True, exist_ok=True)
    source = worker.pick_source()
    if not source:
        sys.exit("no microphone found")
    address = worker.bt_address(source[0]) if source[0].startswith("bluez_input") else None
    if address:
        worker.bt_set_profile(address, ("headset-head-unit", "headset-head-unit-cvsd"))
        time.sleep(2.0)
        source = worker.pick_source() or source
    print("microphone:", source[1], flush=True)
    sink = worker.pick_sink(address) if address else None
    # two beeps: "start reading now"
    rate = 16000
    t = np.arange(int(rate * 0.25)) / rate
    beep = np.concatenate([np.sin(2 * np.pi * 880 * t), np.zeros(int(rate * 0.1)), np.sin(2 * np.pi * 1320 * t)]) * 0.4
    pp = subprocess.Popen(["pw-play", "--raw", *(["--target", sink] if sink else []), "--rate", str(rate), "--channels", "1", "--format", "s16", "-"], stdin=subprocess.PIPE, stderr=subprocess.DEVNULL)
    pp.stdin.write((beep * 32767).astype(np.int16).tobytes())
    pp.stdin.close()
    pp.wait(timeout=10)
    subprocess.run(["notify-send", "-t", "8000", "CTFDeck tuning", "Beep: start reading the sentences, one after another"], stderr=subprocess.DEVNULL)
    print(">>> recording for", SECONDS, "seconds: read the sentences now", flush=True)
    rec = subprocess.Popen(["pw-record", "--target", source[0], "--rate", "16000", "--channels", "1", "--format", "s16", "-"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    buf, end = b"", time.time() + SECONDS
    while time.time() < end:
        chunk = worker.read_audio(rec, 3200, timeout=3.0)
        if not chunk:
            print('  (the microphone stopped delivering audio)', flush=True)
            break
        buf += chunk
    rec.kill()
    with wave.open(str(WAV), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(16000)
        w.writeframes(buf)
    if address:
        worker.bt_set_profile(address, ("a2dp-sink",))
    print(f"saved {len(buf) / 32000:.0f} s to {WAV}")



def guided() -> None:
    """It says each sentence, a beep sounds, and you repeat it. One file per sentence, so nothing has to be aligned."""
    GUIDED.mkdir(parents=True, exist_ok=True)
    source = worker.pick_source()
    if not source:
        sys.exit("no microphone found")
    address = worker.bt_address(source[0]) if source[0].startswith("bluez_input") else None
    if address:
        worker.bt_switch(address, ("headset-head-unit", "headset-head-unit-cvsd"))
        time.sleep(0.8)
    sink = worker.pick_sink(address)
    engine = worker.load_engine()
    print("microphone:", source[1], "| prompts spoken by", engine.name, flush=True)

    def play(samples: np.ndarray, rate: int) -> None:
        p = subprocess.Popen(["pw-play", "--raw", *(["--target", sink] if sink else []), "--rate", str(rate), "--channels", "1", "--format", "s16", "-"], stdin=subprocess.PIPE, stderr=subprocess.DEVNULL)
        p.stdin.write((np.clip(samples, -1, 1) * 32767).astype(np.int16).tobytes())
        p.stdin.close()
        p.wait(timeout=60)

    def beep() -> None:
        r = 16000
        t = np.arange(int(r * 0.12)) / r
        play(np.sin(2 * np.pi * 1000 * t) * 0.35, r)

    subprocess.run(["notify-send", "-t", "6000", "CTFDeck tuning", "Listen to each sentence, then repeat it after the beep"], stderr=subprocess.DEVNULL)
    play(np.concatenate(list(engine.synth("I will say fifteen sentences. After each beep, repeat the sentence. Here is the first one."))).astype(np.float32), engine.rate)
    for i, sentence in enumerate(SENTENCES, 1):
        spoken = np.concatenate(list(engine.synth(sentence))).astype(np.float32)
        play(spoken, engine.rate)
        time.sleep(0.15)
        beep()
        seconds = max(4.5, 0.55 * len(sentence.split()) + 2.5)  # long enough to say it at a relaxed pace
        rec = subprocess.Popen(["pw-record", "--target", source[0], "--rate", "16000", "--channels", "1", "--format", "s16", "-"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        buf, end = b"", time.time() + seconds
        while time.time() < end:
            chunk = worker.read_audio(rec, 3200, timeout=3.0)
            if not chunk:
                print('  (the microphone stopped delivering audio)', flush=True)
                break
            buf += chunk
        rec.kill()
        with wave.open(str(GUIDED / f"{i:02d}.wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(16000)
            w.writeframes(buf)
        print(f"  {i:2}/{len(SENTENCES)} recorded ({seconds:.0f} s)", flush=True)
    if address:
        worker.bt_set_profile(address, ("a2dp-sink",))
    print("saved to", GUIDED)


def load() -> np.ndarray:
    with wave.open(str(WAV), "rb") as w:
        return np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float32) / 32768.0


def turns(audio: np.ndarray, gap_s: float = 0.55) -> list[np.ndarray]:
    """Cut the recording into turns the way the app does: speech, ended by a pause of about half a second."""
    vad, gate = worker.StreamVAD(), worker.Gate()
    spans: list[list[float]] = []
    start = None
    last_speech = 0.0
    for i in range(0, len(audio) - worker.FRAME + 1, worker.FRAME):
        t = i / worker.RATE
        p = vad.prob(audio[i : i + worker.FRAME])
        change = gate.update(p)
        if change is True:
            if spans and t - spans[-1][1] < gap_s:
                start = spans.pop()[0]  # a short pause: the same turn carries on
            else:
                start = max(0.0, t - 0.32)
        elif change is False and start is not None:
            spans.append([start, t])
            start = None
        if gate.speaking:
            last_speech = t
    if start is not None:
        spans.append([start, last_speech])
    return [audio[int(a * worker.RATE) : int((b + 0.3) * worker.RATE)] for a, b in spans if b - a > 0.4]


def leveller(x: np.ndarray, target_db: float = -23.0, max_gain_db: float = 30.0) -> np.ndarray:
    """Scale a turn so its speech is at a steady loudness. Quiet headset audio becomes comparable to normal."""
    r = float(np.sqrt(np.mean(x**2)))
    if r < 1e-5:
        return x
    gain = min(10 ** (target_db / 20) / r, 10 ** (max_gain_db / 20))
    return np.clip(x * gain, -1.0, 1.0).astype(np.float32)


def trim(x: np.ndarray) -> np.ndarray:
    """Keep from the first speech to the last, with a little room, as the app's turn would."""
    vad, gate = worker.StreamVAD(), worker.Gate()
    first = last = None
    for i in range(0, len(x) - worker.FRAME + 1, worker.FRAME):
        p = vad.prob(x[i : i + worker.FRAME])
        gate.update(p)
        if p >= 0.5:
            first = i if first is None else first
            last = i
    if first is None:
        return np.zeros(0, dtype=np.float32)
    return x[max(0, first - 5 * worker.FRAME) : min(len(x), last + 10 * worker.FRAME)]


def score() -> None:
    from faster_whisper import WhisperModel

    files = sorted(GUIDED.glob("*.wav")) if GUIDED.exists() else []
    if files:
        # One file per sentence: nothing to align.
        def read(f: Path) -> np.ndarray:
            with wave.open(str(f), "rb") as w:
                return np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float32) / 32768.0

        clips = [trim(read(f)) for f in files]
        parts = [c for c in clips]
        print(f"guided recording: {len(files)} sentences; {sum(1 for c in clips if c.size == 0)} had no speech at all")
    else:
        if not WAV.exists():
            sys.exit("no recording yet: run `stt_tune.py guided` first")
        audio = load()
        parts = turns(audio)
        print(f"recording: {len(audio) / 16000:.0f} s, found {len(parts)} turns (you were asked to read {len(SENTENCES)} sentences)")
    reference = words(" ".join(SENTENCES))
    tool_words = [w for w in words(" ".join(SENTENCES)) if w in TOOLS]

    prompt_now = worker.PROMPT
    prompt_natural = "The student is working on a capture the flag challenge and asks about tools like binwalk, tshark, sqlmap, exiftool and john."
    hot = "binwalk tshark sqlmap exiftool john rockyou pcap ELF strings canary decompiled"
    models: dict[str, WhisperModel] = {}

    def model(name: str) -> WhisperModel:
        if name not in models:
            models[name] = WhisperModel(name, device="cpu", compute_type="int8", cpu_threads=8, download_root=str(worker.DATA / "whisper"), local_files_only=True)
        return models[name]

    configs = [
        ("small.en  today's settings", "small.en", dict(beam_size=1, initial_prompt=prompt_now), False),
        ("small.en  no prompt", "small.en", dict(beam_size=1), False),
        ("small.en  beam 5", "small.en", dict(beam_size=5, initial_prompt=prompt_now), False),
        ("small.en  beam 5, natural prompt", "small.en", dict(beam_size=5, initial_prompt=prompt_natural), False),
        ("small.en  beam 5, hotwords", "small.en", dict(beam_size=5, hotwords=hot), False),
        ("small.en  beam 5, hotwords + prompt", "small.en", dict(beam_size=5, hotwords=hot, initial_prompt=prompt_natural), False),
        ("small.en  beam 5, hotwords, levelled", "small.en", dict(beam_size=5, hotwords=hot), True),
        ("small.en  beam 5, hotwords, temp fallback", "small.en", dict(beam_size=5, hotwords=hot, temperature=(0.0, 0.2, 0.4)), True),
    ]
    extra = [n for n in sys.argv[2:]]  # e.g. base.en medium.en (only those already downloaded)
    for name in extra:
        configs.append((f"{name}  beam 5, hotwords, levelled", name, dict(beam_size=5, hotwords=hot), True))

    print(f"\n{'setting':46} {'word errors':>11} {'tool words':>11} {'seconds/turn':>13}")
    best = None
    for label, name, opts, level in configs:
        try:
            m = model(name)
        except Exception as e:  # noqa: BLE001
            print(f"{label:46} not available ({e})")
            continue
        out, spent = [], 0.0
        for x in parts:
            t = time.monotonic()
            y = leveller(x) if level else x
            # The worker's own settings (temperature 0.0, no fallback) unless a setting says otherwise.
            segs, _ = m.transcribe(y, language="en", condition_on_previous_text=False, vad_filter=False, no_speech_threshold=0.6, **{"temperature": 0.0, **opts})
            out.append(" ".join(s.text.strip() for s in segs))
            spent += time.monotonic() - t
        heard = words(" ".join(out))
        wer = edit_distance(reference, heard) / max(1, len(reference))
        hit = sum(1 for w in tool_words if w in heard) / max(1, len(tool_words))
        print(f"{label:46} {100 * wer:10.1f}% {100 * hit:10.0f}% {spent / max(1, len(parts)):13.2f}")
        if best is None or wer < best[0]:
            best = (wer, label, out)
    if best:
        print(f"\nbest: {best[1]} ({100 * best[0]:.1f}% word errors)")
        print("what it heard, turn by turn:")
        for i, line in enumerate(best[2], 1):
            print(f"  {i:2}. {line}")


def forget() -> None:
    WAV.unlink(missing_ok=True)
    for f in GUIDED.glob("*.wav") if GUIDED.exists() else []:
        f.unlink()
    print("deleted the tuning recordings")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"record": record, "guided": guided, "score": score, "forget": forget}.get(cmd, lambda: sys.exit(__doc__))()
