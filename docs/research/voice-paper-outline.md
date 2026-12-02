# Paper 2 (outline, nothing measured yet): a realistic voice agent with a small on-device parameter count

Working claim to test, not to assume: a voice agent that listens for a wake phrase, understands you, answers aloud
with natural prosody and can be interrupted can run with a few hundred million on-device parameters on a desktop CPU,
at low idle cost, with the reasoning done by a separate model.

## What exists (Phantom Voice and `voice/worker.py`)

| Part | Model (from the code; verify sizes before publishing) |
|---|---|
| Wake phrase | openWakeWord `hey_jarvis` (tiny classifier on a shared audio front end) |
| Voice activity | Silero VAD v6 (ONNX, one thread) |
| Speech to text | faster-whisper `small.en`, int8, loaded only when a conversation starts and unloaded after 5 idle minutes |
| Speech out | Kokoro-82M (ONNX) with per-mood voice blends and a pitch patch; Piper as fallback |
| Dialogue | not on device: Claude (Haiku for greeting) or a local Qwen/Inkling, chosen by the owner |
| Behaviour | barge-in (interrupt while she speaks), echo cancel, subtitles, spoken pace control, acknowledgements |

## Measurements to make (the paper needs these)

1. **Parameters and memory:** count on-device parameters per component; resident memory idle and in conversation
   (observed once: about 1.7-2.0 GB resident in conversation; wake-only idle after the lazy-load change not yet
   re-measured).
2. **CPU while idle** waiting for the wake phrase (observed once: about 10% of one core; not yet a controlled
   measurement).
3. **Latency:** end of speech to first audio, per component and total, with the model for dialogue stated.
4. **Recognition:** word error rate of the speech-to-text on a fixed set of spoken test sentences, including
   security vocabulary (tool names, flags).
5. **Wake reliability:** false accepts per hour on ordinary speech and misses on recorded "hey jarvis" in several
   voices (`voice/bench/wake_variants.py` already exists for part of this).
6. **Naturalness:** a listener study (the M5-TTS paper pairs automatic metrics with a 10-listener rating; do the
   same), comparing Piper, Kokoro default and the mood-tuned Kokoro. This is the only honest way to claim "realistic".
7. **Interruption:** how often barge-in cuts correctly versus on a cough or the room.

## Threats

One speaker, one microphone, one machine; the realism claim rests on a small listener study; the dialogue model is
not on device, so "powerful" must be defined as the audio front and back end, not the intelligence.

## Related (to read)

M5-TTS (arXiv:2611.10162, 50M-parameter TTS, CPU streaming), LE2E (arXiv:2505.07701, 3.71M-parameter on-device TTS).
