# Voice

Talk to CTFDeck and hear it answer. Everything runs on this computer: your voice and the
challenge text never leave it.

```
microphone -> voice activity detection (Silero) -> speech-to-text (faster-whisper)
                                                          |
                                                      the assistant (same as typing)
                                                          |
speaker  <-  text-to-speech (Kokoro, Piper as fallback)  <-  only the prose of the reply
```

## Install

```
voice/install.sh
```

No sudo. About 1.2 GB: a private Python environment (`~/.local/opt/ctfdeck-voice`) and models
(`~/.local/share/ctfdeck/voice`): `small.en` for listening, Kokoro `af_bella` for speaking (chosen
by ear from five candidates) and Piper `en_US-lessac-medium` as the fallback.

Change the voice with environment variables: `CTFDECK_TTS=piper` for Piper only, or
`CTFDECK_KOKORO_VOICE=af_heart` (or any Kokoro voice). `python voice/bench/voice_samples.py` plays the candidates.
Needs PipeWire's `pw-record` and `pw-play`.

## Use

Press the microphone button in the message box. The orb fills the window while you talk and while it
answers, and moves to the side while tools or agents work. `Esc` or "End voice" stops.

- It does not listen while it speaks, so it does not hear itself. If you wear headphones, tick
  "let me interrupt" and you can talk over it.
- It speaks only the prose of a reply. Commands, hex, paths, links and flags stay on screen
  (`ui/src/voice/speakable.ts`). Every command still needs your approval.

## Pieces

| File | What it does |
|---|---|
| `voice/worker.py` | One process: microphone, voice detection, speech-to-text, text-to-speech, speaker. Switches a Bluetooth headset to call mode while listening. JSON lines on stdin and stdout. |
| `desktop/src/voice.rs` | Starts the worker when voice is turned on and passes its messages to the window as `voice` events. |
| `ui/src/voice/turns.ts` | Decides when you have finished speaking, interruptions, and where the orb goes. |
| `ui/src/voice/speakable.ts` | Decides what may be said aloud. |
| `ui/src/voice/useVoice.ts` | Connects them to the conversation. |

## Check it

```
~/.local/opt/ctfdeck-voice/bin/python voice/worker.py --selftest      # no microphone needed
~/.local/opt/ctfdeck-voice/bin/python voice/worker.py --mic-check 3   # loudness of the microphone
cd ui && npm test                                                     # turn-taking and speakable text
```

The worker's log is `~/.local/share/ctfdeck/voice-worker.log`.

## Known limits

- The system has no default microphone set on some machines; the worker picks the first input.
- Speech starts after the whole reply is written, not while it is being written.
- Whisper can mishear rare words. The worker primes it with tool names (binwalk, nmap, ...).
