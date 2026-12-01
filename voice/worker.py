#!/usr/bin/env python3
"""CTFDeck voice worker: microphone in, speech-to-text, text-to-speech, speaker out.

Everything runs on this computer. Nothing is sent anywhere.

    microphone -> voice activity detection (Silero) -> speech-to-text (faster-whisper)
    text -> text-to-speech (Piper) -> speaker

The desktop app starts this process and talks to it with one JSON object per line.
It decides nothing about the conversation: whether a turn is over, whether to
interrupt, what to say. The interface owns that (ui/src/voice/turns.ts). This
process only hears, writes down and speaks, and reports levels so the orb can move.

Commands, on stdin:
    {"cmd": "start"}                  open the microphone and start listening
    {"cmd": "stop"}                   close the microphone
    {"cmd": "finish"}                 the turn is over: transcribe what was recorded
    {"cmd": "discard"}                it was noise: throw the recording away
    {"cmd": "speak", "text": "...", "id": 7}
    {"cmd": "stop_speaking"}
    {"cmd": "barge_in", "on": true}   allow interrupting while it speaks (use headphones)
    {"cmd": "quit"}

Events, on stdout:
    {"event": "ready", "stt": "small.en", "voice": "en_US-lessac-medium"}
    {"event": "source", "name": "alsa_input...", "description": "Built-in Audio Analog Stereo"}
    {"event": "vad", "speaking": true}
    {"event": "level", "level": 0.42}                  microphone, 0 to 1, about 30 times a second
    {"event": "transcript", "text": "...", "final": true, "ms": 640}
    {"event": "speech_start", "id": 7}
    {"event": "speech_level", "level": 0.3}            what is being played, 0 to 1
    {"event": "speech_end", "id": 7, "interrupted": false}
    {"event": "error", "message": "..."}

Run `worker.py --selftest` to check the whole chain without a microphone.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import queue
import re
import subprocess
import sys
import threading
import time
from collections import deque
from pathlib import Path

import numpy as np

DATA = Path(os.environ.get("CTFDECK_VOICE_DIR", Path.home() / ".local/share/ctfdeck/voice"))
STT_MODEL = os.environ.get("CTFDECK_STT_MODEL", "small.en")
VOICE = os.environ.get("CTFDECK_VOICE", "en_US-lessac-medium")

RATE = 16_000
FRAME = 512  # 32 ms: what the voice activity model takes
PRE_ROLL = 10  # frames kept from before speech started, so the first word is not clipped
START_FRAMES = 2  # consecutive speech frames before "speaking"
STOP_FRAMES = 5  # consecutive quiet frames before "not speaking" (160 ms)
ON, OFF = 0.5, 0.35  # speech probability thresholds, with a gap so it does not flutter
MAX_RECORDING_S = 30  # a stuck microphone cannot record forever
ECHO_COOLDOWN_S = 0.35  # ignore the room's echo for a moment after speaking

# Words the recogniser should expect. Tool names are rare words it would otherwise mangle.
PROMPT = (
    "Capture the flag. binwalk, nmap, strings, exiftool, steghide, gdb, ltrace, ffuf, sqlmap, "
    "hashid, john, openssl, base64, hex, XOR, RSA, PNG, ELF, pcap, SQL injection, flag."
)
# What Whisper tends to invent from silence or breath.
HALLUCINATIONS = {"you", "thank you", "thanks for watching", "bye", "thanks", "okay", "uh", "um", "hmm"}

_out_lock = threading.Lock()


def emit(**event) -> None:
    with _out_lock:
        try:
            sys.stdout.write(json.dumps(event, separators=(",", ":")) + "\n")
            sys.stdout.flush()
        except (BrokenPipeError, ValueError):
            # The app that started this process is gone: stop everything, quietly.
            os._exit(0)


def level_of(samples: np.ndarray) -> float:
    """Loudness from 0 to 1, on a decibel scale so quiet speech still moves the orb."""
    if samples.size == 0:
        return 0.0
    rms = float(np.sqrt(np.mean(np.square(samples.astype(np.float32)))))
    db = 20.0 * math.log10(rms + 1e-6)
    return float(min(1.0, max(0.0, (db + 60.0) / 45.0)))


# ---------------------------------------------------------------- voice activity


class StreamVAD:
    """Silero voice activity detection on a live stream, one 32 ms frame at a time."""

    def __init__(self) -> None:
        import onnxruntime as ort
        import faster_whisper

        path = Path(faster_whisper.__file__).parent / "assets" / "silero_vad_v6.onnx"
        opts = ort.SessionOptions()
        opts.inter_op_num_threads = 1
        opts.intra_op_num_threads = 1
        opts.log_severity_level = 4
        self.session = ort.InferenceSession(str(path), providers=["CPUExecutionProvider"], sess_options=opts)
        self.reset()

    def reset(self) -> None:
        self.h = np.zeros((1, 1, 128), dtype=np.float32)
        self.c = np.zeros((1, 1, 128), dtype=np.float32)
        self.context = np.zeros((1, 64), dtype=np.float32)

    def prob(self, frame: np.ndarray) -> float:
        x = np.concatenate([self.context, frame.reshape(1, -1)], axis=1).astype(np.float32)
        out, self.h, self.c = self.session.run(None, {"input": x, "h": self.h, "c": self.c})
        self.context = x[:, -64:]
        return float(out.reshape(-1)[0])


class Gate:
    """Turns frame-by-frame probabilities into steady 'started speaking' and 'stopped' decisions."""

    def __init__(self) -> None:
        self.speaking = False
        self.run = 0

    def update(self, p: float) -> bool | None:
        """True when speech starts, False when it stops, None when nothing changed."""
        if not self.speaking:
            self.run = self.run + 1 if p >= ON else 0
            if self.run >= START_FRAMES:
                self.speaking, self.run = True, 0
                return True
        else:
            self.run = self.run + 1 if p < OFF else 0
            if self.run >= STOP_FRAMES:
                self.speaking, self.run = False, 0
                return False
        return None


# ----------------------------------------------------------------- speech to text


class Recogniser:
    def __init__(self) -> None:
        from faster_whisper import WhisperModel

        self.model = WhisperModel(
            STT_MODEL,
            device="cpu",
            compute_type="int8",
            cpu_threads=max(2, (os.cpu_count() or 4) // 2),
            download_root=str(DATA / "whisper"),
            local_files_only=True,
        )

    def transcribe(self, audio: np.ndarray) -> str:
        if audio.size < RATE * 0.3:
            return ""
        segments, _ = self.model.transcribe(
            audio,
            language="en",
            beam_size=1,
            temperature=0.0,
            condition_on_previous_text=False,
            vad_filter=False,
            initial_prompt=PROMPT,
            no_speech_threshold=0.6,
        )
        text = " ".join(s.text.strip() for s in segments).strip()
        # A short clip of nothing often comes back as "you" or "thank you".
        if audio.size < RATE * 1.5 and re.sub(r"[^\w ]", "", text).strip().lower() in HALLUCINATIONS:
            return ""
        return text


# ------------------------------------------------------------------ text to speech


class Speaker:
    """Speaks sentences one after another and reports how loud it is, so the orb can follow."""

    def __init__(self) -> None:
        from piper import PiperVoice

        self.voice = PiperVoice.load(str(DATA / "piper" / f"{VOICE}.onnx"))
        self.rate = int(self.voice.config.sample_rate)
        self.queue: queue.Queue[tuple[int, str] | None] = queue.Queue()
        self.cancel = threading.Event()
        self.active = False  # a sentence is being played now
        self.ended_at = 0.0
        self.player: subprocess.Popen | None = None
        self.target: str | None = None  # a specific output, such as the headset; None means the default
        self.lock = threading.Lock()
        threading.Thread(target=self._run, name="speaker", daemon=True).start()

    def say(self, speech_id: int, text: str) -> None:
        self.cancel.clear()
        self.queue.put((speech_id, text))

    def stop(self) -> None:
        self.cancel.set()
        with self.lock:
            if self.player and self.player.poll() is None:
                self.player.kill()
        try:
            while True:
                self.queue.get_nowait()
        except queue.Empty:
            pass

    def busy(self) -> bool:
        return self.active or not self.queue.empty()

    def _run(self) -> None:
        while True:
            item = self.queue.get()
            if item is None:
                return
            speech_id, text = item
            self.active = True
            emit(event="speech_start", id=speech_id)
            interrupted = False
            try:
                interrupted = not self._play(text)
            except Exception as e:  # noqa: BLE001 - a failed sentence must not end the worker
                emit(event="error", message=f"speech failed: {e}")
            finally:
                self.active = False
                self.ended_at = time.monotonic()
                if self.queue.empty() or interrupted:
                    emit(event="speech_end", id=speech_id, interrupted=interrupted)

    def _play(self, text: str) -> bool:
        """Play one text. Returns False if it was cut off."""
        with self.lock:
            self.player = subprocess.Popen(
                ["pw-play", "--raw", *(["--target", self.target] if self.target else []), "--rate", str(self.rate), "--channels", "1", "--format", "s16", "--latency", "60ms", "-"],
                stdin=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
            )
        player = self.player
        step = max(1, self.rate // 40)  # 25 ms
        started = time.monotonic()
        played = 0
        try:
            for chunk in self.voice.synthesize(text):
                pcm = chunk.audio_int16_array
                for i in range(0, len(pcm), step):
                    if self.cancel.is_set():
                        return False
                    piece = pcm[i : i + step]
                    try:
                        player.stdin.write(piece.tobytes())
                        player.stdin.flush()
                    except (BrokenPipeError, ValueError):
                        return False
                    emit(event="speech_level", level=round(level_of(piece / 32768.0), 3))
                    played += len(piece)
                    # Keep to real time, so the orb moves when the sound does.
                    wait = started + played / self.rate - time.monotonic() - 0.06
                    if wait > 0:
                        time.sleep(wait)
            try:
                player.stdin.close()
            except Exception:  # noqa: BLE001
                pass
            player.wait(timeout=10)
            return not self.cancel.is_set()
        finally:
            if player.poll() is None:
                player.kill()
            emit(event="speech_level", level=0.0)


# ------------------------------------------------------------------- microphone


def rank_source(name: str) -> int:
    """Lower is better. A headset you are wearing beats a jack with nothing plugged into it."""
    if name.startswith("bluez_input"):
        return 0
    if ".usb-" in name or name.startswith("alsa_input.usb"):
        return 1
    return 2


def pick_source() -> tuple[str, str] | None:
    """The microphone to use, as (node name, description): a headset first, else the first real input."""
    try:
        nodes = json.loads(subprocess.run(["pw-dump"], capture_output=True, text=True, timeout=5).stdout)
    except Exception:  # noqa: BLE001
        return None
    found = []
    for n in nodes:
        props = (n.get("info") or {}).get("props") or {}
        name = str(props.get("node.name", ""))
        if props.get("media.class") == "Audio/Source" and not name.endswith(".monitor"):
            found.append((rank_source(name), name, str(props.get("node.description", name))))
    found.sort()
    return (found[0][1], found[0][2]) if found else None


def _dump() -> list:
    try:
        return json.loads(subprocess.run(["pw-dump"], capture_output=True, text=True, timeout=5).stdout)
    except Exception:  # noqa: BLE001
        return []


def bt_address(name: str) -> str | None:
    """The Bluetooth address inside a node name such as bluez_input.B0:38:E2:68:87:2A."""
    m = re.search(r"(?:[0-9A-Fa-f]{2}[:_]){5}[0-9A-Fa-f]{2}", name)
    return m.group(0).replace("_", ":").upper() if m else None


def bt_device(address: str) -> tuple[int, str, dict[str, int]] | None:
    """(device id, active profile, {profile name: index}) of a Bluetooth headset."""
    for n in _dump():
        info = n.get("info") or {}
        props = info.get("props") or {}
        if str(n.get("type", "")).endswith("Device") and str(props.get("api.bluez5.address", "")).upper() == address:
            params = info.get("params") or {}
            profiles = {x["name"]: x["index"] for x in params.get("EnumProfile", []) if isinstance(x, dict) and x.get("available") != "no"}
            active = next((x.get("name") for x in params.get("Profile", []) if isinstance(x, dict)), "")
            return int(n["id"]), str(active), profiles
    return None


def bt_set_profile(address: str, wanted: tuple[str, ...]) -> str | None:
    """Switch a headset to the first available profile in `wanted`. Returns the one now active."""
    dev = bt_device(address)
    if not dev:
        return None
    dev_id, active, profiles = dev
    for name in wanted:
        if name in profiles:
            if active != name:
                subprocess.run(["wpctl", "set-profile", str(dev_id), str(profiles[name])], capture_output=True, timeout=5)
            return name
    return None


def pick_sink(address: str | None) -> str | None:
    """The speaker that goes with the microphone: the same headset, if that is what is listening."""
    if not address:
        return None
    for n in _dump():
        props = (n.get("info") or {}).get("props") or {}
        name = str(props.get("node.name", ""))
        if props.get("media.class") == "Audio/Sink" and bt_address(name) == address:
            return name
    return None


class Listener:
    """Reads the microphone, finds speech, and keeps the recording of the current turn."""

    def __init__(self, vad: StreamVAD, recogniser: Recogniser, speaker: Speaker | None) -> None:
        self.vad, self.rec, self.speaker = vad, recogniser, speaker
        self.proc: subprocess.Popen | None = None
        self.thread: threading.Thread | None = None
        self.stop_flag = threading.Event()
        self.barge_in = False
        self.source: str | None = None
        self.lock = threading.Lock()
        self.frames: list[np.ndarray] = []
        self.recording = False
        self.restore: tuple[str, str] | None = None  # (headset address, the profile it had before)

    def start(self) -> None:
        if self.thread and self.thread.is_alive():
            return
        # Look again each time: a headset may have connected since the last time.
        picked = pick_source()
        if not picked:
            emit(event="error", message="no microphone found")
            return
        self.source = picked[0]
        label = picked[1]
        address = bt_address(picked[0]) if picked[0].startswith("bluez_input") else None
        if address:
            # A Bluetooth headset has no microphone in music mode. Switch to call mode while listening.
            dev = bt_device(address)
            self.restore = (address, dev[1]) if dev and dev[1] and not dev[1].startswith("headset") else None
            now = bt_set_profile(address, ("headset-head-unit", "headset-head-unit-cvsd"))
            if now:
                time.sleep(1.0)  # the headset's nodes are rebuilt when the profile changes
                picked2 = pick_source()
                if picked2 and bt_address(picked2[0]) == address:
                    self.source = picked2[0]
                label = f"{label} (call mode)"
            if self.speaker is not None:
                self.speaker.target = pick_sink(address)
        elif self.speaker is not None:
            self.speaker.target = None
        emit(event="source", name=self.source, description=label)
        self.stop_flag.clear()
        self.thread = threading.Thread(target=self._run, name="listener", daemon=True)
        self.thread.start()

    def stop(self) -> None:
        self.stop_flag.set()
        if self.proc and self.proc.poll() is None:
            self.proc.kill()
        # Give the headset back to music mode.
        if self.restore:
            address, profile = self.restore
            self.restore = None
            bt_set_profile(address, (profile,))

    def finish(self) -> None:
        audio = self._take()
        threading.Thread(target=self._transcribe, args=(audio,), daemon=True).start()

    def discard(self) -> None:
        self._take()

    def _take(self) -> np.ndarray:
        with self.lock:
            frames, self.frames, self.recording = self.frames, [], False
        return np.concatenate(frames) if frames else np.zeros(0, dtype=np.float32)

    def _transcribe(self, audio: np.ndarray) -> None:
        started = time.monotonic()
        try:
            text = self.rec.transcribe(audio)
        except Exception as e:  # noqa: BLE001
            emit(event="error", message=f"transcription failed: {e}")
            text = ""
        emit(event="transcript", text=text, final=True, ms=int((time.monotonic() - started) * 1000))

    def _run(self) -> None:
        self.proc = subprocess.Popen(
            ["pw-record", "--target", self.source, "--rate", str(RATE), "--channels", "1", "--format", "s16", "--latency", "32ms", "-"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        self.vad.reset()
        gate = Gate()
        pre: deque[np.ndarray] = deque(maxlen=PRE_ROLL)
        count = 0
        recorded_since = 0.0
        want = FRAME * 2
        try:
            while not self.stop_flag.is_set():
                raw = self.proc.stdout.read(want)
                if len(raw) < want:
                    break
                frame = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
                count += 1
                if count % 1 == 0:
                    emit(event="level", level=round(level_of(frame), 3))

                speaking_now = self.speaker is not None and (
                    self.speaker.busy() or time.monotonic() - self.speaker.ended_at < ECHO_COOLDOWN_S
                )
                if speaking_now and not self.barge_in:
                    # Half duplex: it does not listen to itself. Use headphones and allow barge-in to interrupt.
                    gate.speaking, gate.run = False, 0
                    pre.clear()
                    continue

                p = self.vad.prob(frame)
                if speaking_now and p < 0.85:
                    continue  # interrupting needs clear speech, not the room's echo

                change = gate.update(p)
                with self.lock:
                    if not self.recording:
                        pre.append(frame)
                    if change is True:
                        self.recording, recorded_since = True, time.monotonic()
                        self.frames = list(pre)
                        pre.clear()
                        emit(event="vad", speaking=True)
                    elif self.recording:
                        self.frames.append(frame)
                if change is False:
                    emit(event="vad", speaking=False)
                if self.recording and time.monotonic() - recorded_since > MAX_RECORDING_S:
                    self.finish()
        finally:
            if self.proc and self.proc.poll() is None:
                self.proc.kill()


# ------------------------------------------------------------------------ main


def serve() -> None:
    try:
        vad = StreamVAD()
        rec = Recogniser()
        speaker = Speaker()
    except Exception as e:  # noqa: BLE001
        emit(event="error", message=f"could not load the speech models: {e}")
        sys.exit(2)
    listener = Listener(vad, rec, speaker)
    emit(event="ready", stt=STT_MODEL, voice=VOICE)

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
            cmd = msg.get("cmd")
            if cmd == "start":
                listener.start()
            elif cmd == "stop":
                listener.stop()
            elif cmd == "finish":
                listener.finish()
            elif cmd == "discard":
                listener.discard()
            elif cmd == "speak":
                text = str(msg.get("text", "")).strip()
                if text:
                    speaker.say(int(msg.get("id", 0)), text[:1500])
            elif cmd == "stop_speaking":
                speaker.stop()
            elif cmd == "barge_in":
                listener.barge_in = bool(msg.get("on"))
            elif cmd == "quit":
                break
        except Exception as e:  # noqa: BLE001 - one bad command must not kill the worker
            emit(event="error", message=f"bad command: {e}")
    listener.stop()
    speaker.stop()


def selftest() -> int:
    """Say a sentence, hear it back through the voice detector and the recogniser."""
    ok = True

    def check(name: str, good: bool, detail: str = "") -> None:
        nonlocal ok
        ok = ok and good
        print(f"{'ok  ' if good else 'FAIL'} {name} {detail}")

    t = time.monotonic()
    vad, rec, speaker = StreamVAD(), Recogniser(), Speaker()
    check("models load", True, f"({time.monotonic() - t:.1f}s)")

    phrase = "Run binwalk on the image and look for a hidden zip archive."
    t = time.monotonic()
    chunks = list(speaker.voice.synthesize(phrase))
    pcm = np.concatenate([c.audio_float_array for c in chunks]).astype(np.float32)
    check("text to speech", pcm.size > speaker.rate, f"({pcm.size / speaker.rate:.1f}s of audio in {time.monotonic() - t:.1f}s)")

    audio = np.interp(np.linspace(0, len(pcm), int(len(pcm) * RATE / speaker.rate), endpoint=False), np.arange(len(pcm)), pcm).astype(np.float32)
    silence = np.zeros(RATE, dtype=np.float32)
    stream = np.concatenate([silence, audio, silence])

    gate, events = Gate(), []
    for i in range(0, len(stream) - FRAME + 1, FRAME):
        change = gate.update(vad.prob(stream[i : i + FRAME]))
        if change is not None:
            events.append((change, i / RATE))
    started = [e for e in events if e[0]]
    stopped = [e for e in events if not e[0]]
    check("voice activity: speech found", len(started) >= 1 and len(stopped) >= 1, f"{events}")
    check("voice activity: starts after the silence", bool(started) and started[0][1] >= 0.9, "")

    t = time.monotonic()
    text = rec.transcribe(stream)
    took = time.monotonic() - t
    low = text.lower()
    check("speech to text", all(w in low for w in ("binwalk", "zip")), f"-> {text!r} ({took:.1f}s)")
    check("silence is not invented into words", rec.transcribe(np.zeros(RATE * 2, dtype=np.float32)) == "")
    names = ["alsa_input.pci-0000_00_1f.3.analog-stereo", "bluez_input.AA_BB_CC.0", "alsa_input.usb-Cam-00.mono"]
    check("microphone choice: headset, then usb, then built-in", [n for _, n in sorted((rank_source(n), n) for n in names)] == [names[1], names[2], names[0]])
    print("PASS" if ok else "FAILED")
    return 0 if ok else 1


def mic_check(seconds: float) -> int:
    picked = pick_source()
    print("source:", picked)
    if not picked:
        return 1
    source = picked[0]
    proc = subprocess.Popen(["pw-record", "--target", source, "--rate", str(RATE), "--channels", "1", "--format", "s16", "-"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    levels = []
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        raw = proc.stdout.read(FRAME * 2)
        if len(raw) < FRAME * 2:
            break
        levels.append(level_of(np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0))
    proc.kill()
    if not levels:
        print("no audio arrived")
        return 1
    print(f"frames={len(levels)} level min={min(levels):.2f} mean={sum(levels) / len(levels):.2f} max={max(levels):.2f}")
    return 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--selftest", action="store_true", help="check the whole chain without a microphone")
    ap.add_argument("--mic-check", type=float, metavar="SECONDS", help="listen for a few seconds and print the levels")
    args = ap.parse_args()
    if args.selftest:
        sys.exit(selftest())
    if args.mic_check:
        sys.exit(mic_check(args.mic_check))
    serve()
