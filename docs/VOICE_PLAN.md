# Voice plan: talk to it like a person

This is a living document. Anything the owner asks for about voice is added to the list below and committed.
The goal in one sentence: **it should feel like talking to a person, not to a robot.**

## 1. Requirements (the owner's words, numbered)

| # | Requirement | Status |
|---|---|---|
| R1 | Whenever I call it ("Hey Jarvis"), it responds. It listens at all times, like Siri. | wake works; re-arm bug fixed (phantom wake) |
| R2 | **Even while it is explaining something I can interrupt it and ask, and it speaks normally without any issues.** | P1 and P2 built and tested (see section 5); needs a live trial |
| R3 | It should speak naturally, like a human; add emotion so it feels alive. | built: pace and orb colour follow the mood of each sentence, a short acknowledgement when the answer is slow, replies written to be spoken (needs a live listen) |
| R4 | The orb appears at the bottom middle of the screen over any other application, rising in with an animation, **only the orb** (no box), a bit bigger. | done |
| R5 | The listening sound is the soft marimba (number 1). Low and pleasant, nothing high. | done |
| R6 | When it starts listening there must be no 3 to 5 second delay that loses speech. | done (0.4 s; models preloaded) |
| R7 | The tuning session must be redesigned (it did not work): sentences on screen, one continuous recording. | built and tested without a microphone (P7); needs your voice |
| R8 | Everything stays on this computer. Nothing is recorded or kept before the wake phrase. | holds |
| R9 | Voice never approves or runs a command. The student approves in the interface. | holds |

| R10 | **Next:** turn it into a really powerful voice command tool that is connected to the internet. | not started: needs a design first (section 11) |
| R11 | It should wake on alternatives such as "Hey Jarvis", "Hi/Okay/Yo Jarvis" and just "Jarvis". | built and measured (section 11); a lone "Hey!" is NOT possible, see there |

Rule: new asks are appended here with a number and committed.

## 2. How it works today

```
 headset/mic --pw-record--> worker.py ------------------------------------------+
                            |  Silero VAD, "hey jarvis" model (wake mode)       |
                            |  faster-whisper small.en  (speech -> text)        |
                            |  Kokoro af_bella / Piper  (text -> speech)        |
                            +--JSON lines--> desktop/src/voice.rs --events--> window (React)
                                                                                |
   ui/src/voice/turns.ts   turn-taking state machine (ticks come from level events)
   ui/src/voice/useVoice.ts  asks the assistant, speaks the STORED reply sentence by sentence
   ui/src/components/VoiceStage / OverlayApp   the orb (in-app, and the floating window)
   crates/ (Backend session)  `ask` streams "reply" pieces; one shared `stop` flag cancels
```

Who owns what: `voice/`, `ui/`, `desktop/src/voice.rs` are the Interface session's. `crates/` is the Backend session's.

## 3. Gaps against R2 and R3 (found by reading the code, and by an independent review)

1. **It speaks only after the whole reply is stored.** Speech starts seconds late. (The backend already streams the reply in pieces.)
2. **Interruption cannot work properly.** While it speaks, the worker ignores the microphone ("half duplex") unless the owner ticks a headphones box, and even then the decision travels worker -> desktop -> window -> worker, through a window that may be minimized. That cannot feel human. (A review found that barge-in could not trigger at all; the clock-driven fix helps but the path is still too long.)
3. **Nothing happens to the reply that was cut.** The assistant does not know what was already said when you cut in.
4. **"Hey Jarvis" is ignored while it speaks.**
5. **On laptop speakers it would hear itself.** Only a headset avoids this today.
6. **One `pw-play` process per sentence** leaves small gaps and can clip the first syllable on Bluetooth.
7. **No quick acknowledgement,** one speaking pace for everything, no emotion.

## 4. The new architecture

Principles:
- **Timing-critical audio decisions live in the worker, next to the audio.** Ducking, stopping and resuming speech happen in under a few hundred milliseconds, without a round trip through the interface. The interface keeps conversation-level decisions: what to ask, what to cancel, what to say next.
- **Stream everything.** Reply pieces -> speakable text -> speech, sentence by sentence, as they arrive. One player process per reply.
- **The microphone is always open while the conversation lasts,** including while the assistant speaks.

```
                        reply pieces (streaming)
  assistant  ------------------------------------------>  UI: StreamingSpeaker
  (crates/)   <---- cancel (reply only) ----+               |  filter: only prose (open code fences tracked)
                                            |               |  speak_begin / speak_text / speak_end
                                            |               v
                                    UI: ConversationManager        worker: PlaybackLoop (one player per reply)
                                      remembers what was SPOKEN         |  ducks on speech onset (0.15 s)
                                      adds it to the next question      |  stops if speech lasts 0.3 s
                                            ^                           |  resumes if it was a cough
                                            |   interrupted{id, spoken_text}
                                            +---------------------------+
  microphone --(echo-cancelled when on speakers)--> worker: CaptureLoop: VAD + wake model run ALL the time
```

Tools and parts:
- **PipeWire `libpipewire-module-echo-cancel`** (installed; WebRTC audio processing is present) for laptop speakers: loaded at runtime with named nodes, unloaded on exit, speech and chime routed through its sink so it has a reference. No persistent system config without asking.
- **Existing:** Silero VAD, openWakeWord, faster-whisper, Kokoro, the marimba chime, the floating orb.
- **No new downloads** are needed for phases 1 to 5.

Interruption rules (worker):
1. Speech onset while it is speaking: duck the volume at once (a person lowers their voice when you start to talk).
2. If your speech lasts about 300 ms: stop the player, emit `interrupted` with the text actually spoken so far, and listen to you.
3. If it was a click or a cough (under 300 ms): resume at full volume. Nothing is lost.
4. "Hey Jarvis" during speech always interrupts. Its own voice saying "Jarvis" must not trigger it (the speech is excluded from the wake model while it plays, or echo-cancelled).

Cancel rules (built; the backend now has a reply-only cancel):
- `cancel_reply` stops only the reply being written; `stop` still stops everything. A running command or agent is never touched by an interruption.
- A cancelled reply is a normal outcome, not an error: what was written is kept in the conversation, marked "(interrupted)", with no red card. An unfinished command block is dropped, so half a command is never offered.
- The next question goes exactly as you said it. (An earlier design added a "[you were interrupted while saying ...]" line to it; that showed up in your own chat bubble, so it was dropped. The worker still reports what had been said in the `interrupted` event, kept for a later, invisible use.)

## 5. Phases (each with a numeric target and a scripted test; commit per phase)

| Phase | What | Target | Test |
|---|---|---|---|
| P1 (built) | Stream speech from the reply pieces; one player per reply; speakable filter that tracks open code fences; never speak the stored message a second time | first spoken word within 1.5 s of the owner stopping (cloud model) | scripted: fake reply stream with a code fence split across chunks |
| P2 (built) | Worker-side interruption: duck, stop, resume, `interrupted{spoken_text}` | the voice dips at the first clear speech frame; it stops about 0.5 s after you start (measured 487 ms; the speech detector needs about 0.2 s to be sure it is speech); a 150 ms cough does not stop it | file-as-microphone harness: overlapping speech stops playback; a cough does not; the event carries the spoken text |
| P3 (built) | Cancel semantics + context handoff (needs a Backend request) | an interrupted reply costs no red error card; the next answer refers to what was heard | UI logic tests; Backend test for a reply-only cancel |
| P4 (covered) | "Hey Jarvis" while it speaks | interrupts within 500 ms; own voice never triggers it | harness |
| P5 (built; echo amount not measured) | Echo cancellation for speakers | 15 dB or more of echo removed; interruption works on laptop speakers | measured with the loopback harness |
| P6 (built) | Naturalness: short acknowledgement when the first sentence is more than 0.7 s away, pace per state, emotion cues, the orb reacting to tone | owner's judgement | listening session |
| P7 (built) | Tuning session redesign: sentences in a floating window, one continuous recording, per-sentence scoring | complete 15 sentences with no stall | scripted |

## 6. Requests to the Backend session (`crates/`) (all done by the Interface session, on the owner's instruction)

1. A **reply-only cancel** (a separate flag from the one tool runs use), whose cancelled `ask` returns normally with the partial reply saved, marked as interrupted, and records no failure note.
2. Keep the partial reply in the conversation history so the next turn sees it.
3. (Optional) the "spoken-style" line in `SYSTEM` that was already requested.

## 7. Risks and constraints

- Voice never approves or runs anything. Nothing is recorded before the wake phrase. No audio leaves this computer.
- A Bluetooth headset in call mode is narrowband; a wired headset or the laptop microphone is better for accuracy.
- Test processes that switch the headset profile can disturb the running app's microphone. Tests use the file-as-microphone mode, which skips profile switching.
- Echo cancellation changes system audio routing: it must be loaded and unloaded cleanly and must never become the default device.

## 8. Progress log

- P1: `ui/src/voice/stream.ts` speaks the reply as its pieces arrive (never from inside an open code block); the worker keeps one player per reply (`speak` per sentence, then `speak_end`). Tests: `ui/src/voice/stream.test.ts`.
- P2: the worker keeps listening while it speaks, dips its voice at the first clear speech frame, stops after about 0.22 s of sustained speech and reports `interrupted{id, spoken_text}`. Test: `voice/bench/interrupt_test.py` (stops 487 ms after the first word; a cough is ignored; the reply otherwise finishes).
- P3: the backend half is done (see section 6): `cancel_reply`, partial reply kept, no failure note. See section 9 for the later change to the note.
- Not yet: P4 (wake phrase while it speaks), P5 (echo cancellation for speakers; interruption is on by default and assumes a headset), P6 (acknowledgements, pace, emotion), P7 (tuning redesign).

## 9. Review of P1 and P2 (Opus 5.5, read-only) and what was done

Fixed, each with a test where one can be written without a microphone:
- The echo cooldown after a reply swallowed the first 350 ms of your question, and with a short "Wait." the orb stayed on "Listening" for 30 s. With barge-in there is now no cooldown, and a speaking gate is never dropped without a "stopped" event. Test: what you say while cutting in is heard whole, and the end of it is reported.
- `speech_end` could reach the interface before `interrupted` and wipe your recording. The speaker now announces `interrupted` first, and the interface ignores the `speech_end` of an interrupted reply.
- `ReplyStream` re-split the growing text, so a moving boundary dropped sentences, and a command split across pieces could be said (`cat flag.` / `txt`). It now commits by character position, needs white space after a full stop, and holds back anything inside an open backtick or code block. Decimals and addresses are no longer split. Four-space indented code is never spoken. Tests cut one reply into pieces of 1, 2, 3, 5, 7, 11 and 40 characters and require the same sentences every time.
- `say` and `stop` raced (a sentence of the cut reply could play after you interrupted); both now run under one lock, and "stopped" is one rule (`floor`). A player that was closing could not be stopped, and a kill was not followed by a wait (zombie); both fixed.
- The player was closed after 1.5 s of silence mid-reply, which made the orb flicker and could overwrite your turn; it now waits for `speak_end` or 8 s, and a sentence already on its way no longer overwrites a turn in which you have started to talk.
- A gap between sentences (the next one was made only after the last one was played): the next sentence is now made while the current one plays.
- Speech ids restart at 0 after a window reload while the worker lives on, which dropped all speech: ids now start from the clock.
- Barge-in on laptop speakers would interrupt itself: the worker now listens while it speaks only for a Bluetooth or USB headset, or when you ticked the box yourself (or in the file-as-microphone test mode).
- The interface: `onAsk` called an old copy of the send function; the stream of a new question is now created at the moment it is really sent; the cancel is requested only while a reply is being written; the "you were interrupted while saying" note is cleaned of brackets and quotes, expires after two minutes and stays in its own conversation; a last piece of the reply that arrived after the stored one is spoken.

P5 (echo cancellation for room speakers): built as `EchoCanceller` in the worker. It runs PipeWire's WebRTC canceller as its own small process (two virtual devices while it runs; nothing written to the system configuration; it dies with the worker), is off unless you tick "I am using speakers", and lets interruption work on speakers. `voice/bench/echo_test.py` proves it starts and stops cleanly and never changes your default devices. **How many decibels of echo it removes has NOT been measured**: that needs a real speaker and microphone in a room. Try it on speakers and tell me if it still interrupts itself.

P4 ("Hey Jarvis" while it speaks): a reply is only ever spoken during a conversation, when the worker is already in talk mode; there, "Hey Jarvis, wait" interrupts like any speech and the phrase is stripped from the question (self-test: a leading 'hey jarvis' is not part of the question).

## 10. What has and has not been verified

Verified by scripts, with no microphone and no sound (a WAV file stands in for the microphone): interruption timing (about 0.46 to 0.49 s from the first word to the stop), that a cough does not interrupt, that the whole of what you say while cutting in is heard and its end reported, the order of events, reply streaming in any cut of pieces, the backend cancel (its command path and that it never raises the tools' stop flag), the echo canceller's lifecycle, the tuning recorder and scorer.

NOT verified, because it needs you, your headset and a room: how it feels live; whether the headset's own voice leaks into its microphone and makes it cut itself off (the knobs are `INTERRUPT_FRAMES` and the 0.8 speech threshold in `voice/worker.py`); how many decibels of echo the canceller removes on speakers; the scores of the tuning scorer on your voice (the numbers seen so far came from a generated voice and say nothing about yours). P4 is covered by reasoning and the self-test of the wake-phrase prefix, not by its own test.

## 11. Wake phrases, and Gemini's audit (1 Dec)

Measured with generated voices (`voice/bench/wake_variants.py`, four voices, at -20 and -33 dBFS): "Hey / Hi / Okay / Yo Jarvis" fire for 4 of 4 voices, in every case. A bare "Jarvis" fires for 3 of 4 (the model learned "hey jarvis"; the name alone is weaker, and a British voice scores only 0.1 to 0.4). A lone "Hey!" or "Hey" scores 0.08 to 0.26: the model only knows the name, and "hey" alone would also fire on a large share of ordinary speech, so it is not offered. The thresholds were lowered (0.5 to 0.4, fire-now 0.8 to 0.65) after checking that the highest score on 19 things that are not calls is 0.21; nothing that is not a call fires. If it fires too often in your room, set `CTFDECK_WAKE_THRESHOLD=0.5`. A custom wake word model (for example a plain "Jarvis" or any name you like) could be trained later with openWakeWord's own tools.

From Gemini's report (`~/Desktop/ctfdeck-architecture-and-voice-report.md`), done: the wake model is no longer reloaded on the microphone thread (a reset takes 5 ms instead of 150 ms); the chime counts as the speaker's own sound; the overlay is used unless the window is focused AND visible AND not minimised; the microphone retry never gives up while the switch is lit (once a minute after the quick tries); Claude's answer is passed on as it is written (so a spoken reply starts at the first sentence; tested with a fake program and checked once against the real Claude Code). Not done from that report, as they are large and separate: the backend lock/concurrency redesign, generated TypeScript types, the redirect check in the web request lab (a real security gap worth doing next), the fixed 64-slot process registry, log rotation, splitting `worker.py`. P4 and P5 in that report were out of date; both are done (section 9).

## 12. R10: web search and tools by voice (2 Dec)

Owner's answers: search the internet by the fastest, easiest, lowest-token route; the voice reports what it found and asks "should I proceed?".

**Route chosen:** Claude Code's built-in `WebSearch` tool (`--tools WebSearch --allowedTools WebSearch`, nothing else enabled). No API key, no MCP server, no extra process; one query measured at about 19 s. Only for Claude; local models cannot search.
**Privacy:** a web request sends only the spoken question (cut to 1,000 characters). No challenge files, notes, target or history. The system prompt (`WEB_SYSTEM`) tells the model to put nothing else in a query. It is audited as "searched the web".
**Untrusted data:** search results are data; the prompt says never to follow instructions in them.
**Output:** at most four short sentences, then "Should I proceed?"; sources are `SRC: url` lines, shown on screen and never spoken (`speakable` drops them).
**Trigger:** only an explicit spoken web phrase ("search the web for", "search online for", "search the internet for", "look up online", "google", "web search"). Everyday phrasing ("find out what this binary does", "search for the flag in the pcap") is not a web search. Typed text never searches. `isWebSearch` / `webQuestion` in `speakable.ts`.
**"Should I proceed?":** a spoken "yes" is an ordinary question to the assistant, which then proposes the next step. A command it proposes still needs a click in the app (R9). Nothing is loosened.
**Done:** phase 1 (search + sources + question), tests: `only_a_web_request_gets_the_search_tool`, UI speakable test.
**Redirect gap fixed:** the request lab no longer uses `curl --location`; `HttpRequest::send` follows each redirect itself and passes every hop to `scope::check` first (tests: `a_redirect_out_of_scope_is_not_requested`, `redirects_are_read_and_made_absolute`).
**Not done:** voice intents for app actions ("open the second challenge", "read me the notes"), read-only first; live trial.

## 13. Review fixes (2 Dec)

- Web search obeys Offline mode and engagements: the web branch of `ask` checks `must_stay_local` before anything is audited or sent (test `web_search_is_refused_offline_and_for_engagements`). The chosen model is kept; with a local model the voice says web search needs Claude. The trigger is explicit web phrases only (speakable test).
- Pace commands: only a whole utterance that is a command or a complaint about the pace changes it ("how can I speed up hashcat" is a question). `ui/src/voice/pace-cases.json` is a copy of Phantom Voice's `tests/speed_cases.json`; `mood.test.ts` runs every case. The spoken confirmation already sent `speak_end`.
- The first voice question on the home screen is spoken: `onStart` is given the new challenge's id (`asking.test.ts`).
- Stale questions: each spoken question has a sequence number; `waitForTurn` waits for the cancelled turn to finish (no fixed 4 s) and a question replaced by a newer one or an interruption is never sent (`asking.test.ts`).
- The worker reports an interruption with the newest reply's id (the one `stop()` silences), so `cancel_reply` is sent; the chime is silent under `CTFDECK_TEST_NOPLAY` (self-test).
- Web answers are untrusted: stored under the `claude-web` provider, no approval card is taken from them, and later prompts label them as untrusted web content (test `a_web_answer_offers_no_command_and_is_marked_untrusted_later`).
- Cancel reaches a local model while it loads or reads the prompt: checked between loading steps and every 100 ms; the request reads on its own thread (tests `a_cancel_reaches_*`). A cancelled load keeps loading for the next question.
- The laptop installer packs the newest `.deb` (`ls -t`).
