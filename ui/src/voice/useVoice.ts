// Voice conversation: connects the worker (microphone and speaker) to the turn
// logic, the "speak only prose" filter and the app.
import { useCallback, useEffect, useRef, useState, type MutableRefObject } from 'react';
import { speakable, sentences } from './speakable';
import { ReplyStream } from './stream';
import { lastIdBefore } from './asking';
import { ACKNOWLEDGEMENTS, moodOf, nextPace, paceIntent, PITCH, SPEED, type Mood } from './mood';
import { api } from '../api';
import { initialTurn, orbFor, step, type TurnAction, type TurnEvent, type TurnMetrics, type TurnPhase, type TurnState } from './turns';
import { savedVoice } from './voices';
import { savedMic, saveMic } from './mics';
import { voiceApi, type VoiceCommand, type VoiceEvent } from './client';
import type { ChatMessage } from '../types';

interface Options {
  /**
   * Ask the assistant (App waits for the turn with `waitForTurn` from ./asking). Call `onStart` with the challenge the question really goes to, right before it is sent; it
   * returns false when a newer question (or an interruption) took over, and then the question must not be sent.
   * `isCurrent` says the same without starting, for waiting. Resolves false if it could not be sent, or with a
   * sentence to say aloud instead (a refusal, such as a web search with a local model).
   */
  onAsk: (text: string, onStart: (challengeId: string) => boolean, isCurrent: () => boolean) => Promise<boolean | string>;
  /** Show a message to the user. */
  onNotice: (message: string) => void;
  /** The open challenge, and its conversation, to find the reply to speak. */
  challengeId: string;
  messages: ChatMessage[];
  /** True while a tool or an agent is running. */
  working: boolean;
  /** Cancel the reply being written (only ever asked while no tool or agent is running). */
  onCancelReply: () => void;
  /** Shared loudness for the orb: the microphone while you talk, the voice while it talks. */
  level: MutableRefObject<number>;
}

const CAPTIONS: Record<TurnPhase, string> = {
  idle: 'Say something',
  hearing: 'Listening…',
  endpointing: 'Listening…',
  transcribing: 'Writing that down…',
  thinking: 'Thinking…',
  working: 'Working on it…',
  speaking: 'Speaking…',
};

/** The question that is out, and where its answer will appear. */
interface Waiting {
  challengeId: string;
  /** The last message before the question; the answer is the first agent message after it. */
  lastId: string;
  /** The question has really been sent (until then no stored message can be its answer). */
  started?: boolean;
  /** Which question this is: a newer one, a pace command or an interruption makes an older one stale. */
  seq: number;
}

/** The owner ticked the interrupt box themselves (a wired headset, say): trust it even where no headset was detected. */
function bargeForced(): boolean {
  try {
    return localStorage.getItem('ctfdeck.bargeIn') === '1';
  } catch {
    return false;
  }
}

export function useVoice({ onAsk, onNotice, challengeId, messages, working, level, onCancelReply }: Options) {
  const [turn, setTurn] = useState<TurnState>(initialTurn);
  const [heard, setHeard] = useState('');
  // What is being said aloud right now: the sentences of the current reply, for the subtitles.
  const [said, setSaid] = useState('');
  const saidId = useRef(-1);
  const saidClear = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [bargeIn, setBargeInState] = useState(() => {
    try {
      return localStorage.getItem('ctfdeck.bargeIn') !== '0'; // on unless the owner turned it off
    } catch {
      return true;
    }
  });
  const [lastMetrics, setLastMetrics] = useState<TurnMetrics | null>(null);
  const [mic, setMic] = useState('');
  const [mics, setMics] = useState<{ name: string; label: string }[]>([]);
  const [chosenMic, setChosenMic] = useState(savedMic);
  const [muted, setMuted] = useState(false);
  const mutedRef = useRef(false);
  mutedRef.current = muted;
  const [mood, setMood] = useState<Mood>('calm');
  // Room speakers instead of a headset: take its own voice out of the microphone (off unless the owner turns it on).
  const [echoCancel, setEchoCancelState] = useState(() => {
    try {
      return localStorage.getItem('ctfdeck.echoCancel') === '1';
    } catch {
      return false;
    }
  });
  const ackTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const ackIndex = useRef(0);
  // Always listening for the wake phrase. Nothing is recorded or transcribed until it is heard.
  const [alwaysOn, setAlwaysOnState] = useState(() => {
    try {
      const saved = localStorage.getItem('ctfdeck.alwaysOn');
      return saved === null ? true : saved === '1'; // on unless you turned it off
    } catch {
      return false;
    }
  });
  const alwaysOnRef = useRef(alwaysOn);
  alwaysOnRef.current = alwaysOn;
  const [wakePhrase, setWakePhrase] = useState<string | null>(null);
  const lastTick = useRef(0);
  const rearmTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const rearmTries = useRef(0);
  // False from pressing the button until the microphone is actually live: speech before that is lost.
  const [live, setLive] = useState(false);
  const heardSomething = useRef(false);
  const liveRef = useRef(false);
  const spokeRef = useRef(false);

  const state = useRef(turn);
  const waiting = useRef<Waiting | null>(null);
  const askSeq = useRef(0);
  // Ids of spoken replies only ever grow, even across a reload of the window (the worker outlives it).
  const speechId = useRef(Math.floor(Date.now() / 1000));
  // The reply being spoken as it is written, and what the owner heard of the last one that was cut off.
  const stream = useRef<ReplyStream | null>(null);
  const streamId = useRef(0);
  const cancelReply = useRef(onCancelReply);
  cancelReply.current = onCancelReply;
  const workingNow = useRef(working);
  workingNow.current = working;
  const turnId = useRef(0); // numbers each 'finish', so a late transcript cannot feed the next turn
  const ask = useRef(onAsk);
  const notice = useRef(onNotice);
  const here = useRef({ challengeId, messages });
  ask.current = onAsk;
  notice.current = onNotice;
  here.current = { challengeId, messages };

  // Commands go to the worker one at a time and in order. Each call to the desktop app is
  // handled on its own thread, so without this a "stop" could overtake the sentences before it.
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const send = useCallback((cmd: VoiceCommand) => {
    // Every sentence carries the voice chosen in Settings, every request to listen the chosen microphone.
    const out: VoiceCommand =
      cmd.cmd === 'speak'
        ? { ...cmd, voice: savedVoice() }
        : cmd.cmd === 'start' || cmd.cmd === 'arm' || cmd.cmd === 'rearm'
          ? { ...cmd, mic: savedMic() }
          : cmd;
    queue.current = queue.current.then(() => voiceApi.send(out)).catch((e) => notice.current(String(e)));
  }, []);

  // The microphone was lost (the headset's link stalled, the worker died). With always-on listening, keep
  // trying to start again, slower each time, instead of leaving the switch lit while nothing is listening.
  const scheduleRearm = useCallback(() => {
    if (!alwaysOnRef.current) return;
    if (rearmTimer.current !== null) clearTimeout(rearmTimer.current);
    // Never give up while the switch is lit: after the quick tries, keep trying once a minute (a headset that is
    // switched on again later comes back by itself).
    const delays = [1500, 3000, 6000, 12000, 20000];
    const tries = rearmTries.current;
    if (tries === delays.length) notice.current('Still looking for the microphone. It will reconnect by itself when the headset is back.');
    rearmTries.current = tries + 1;
    rearmTimer.current = setTimeout(() => {
      rearmTimer.current = null;
      if (alwaysOnRef.current && !state.current.voiceOn) send({ cmd: 'arm' });
      else if (alwaysOnRef.current) scheduleRearm(); // in a conversation: try again afterwards
    }, delays[Math.min(tries, delays.length - 1)] * (tries >= delays.length ? 3 : 1));
  }, [send]);

  // The owner's pace ("talk faster"), kept between sessions. Every sentence is spoken at it, times its mood's pace.
  const pace = useRef<number>(
    (() => {
      try {
        const v = Number(localStorage.getItem('ctfdeck.voicePace'));
        return v >= 0.7 && v <= 1.6 ? v : 1;
      } catch {
        return 1;
      }
    })(),
  );

  // Say one sentence at the pace and pitch of its mood, and let the orb take that colour.
  const speakPart = useCallback(
    (id: number, text: string) => {
      const m = moodOf(text);
      setMood(m);
      if (saidClear.current) clearTimeout(saidClear.current);
      // A new reply starts a new subtitle; later sentences of the same reply follow it, the last two kept.
      // Decided now: when React runs the update, the id has already moved on.
      const sameReply = id === saidId.current;
      setSaid((old) => (sameReply ? `${old} ${text}`.split(/(?<=[.!?])\s+/).slice(-2).join(' ') : text));
      saidId.current = id;
      send({ cmd: 'speak', id, text, speed: SPEED[m] * pace.current, pitch: PITCH[m] });
    },
    [send],
  );
  const clearAck = useCallback(() => {
    if (ackTimer.current !== null) clearTimeout(ackTimer.current);
    ackTimer.current = null;
  }, []);
  // Say one short sentence of our own as this turn's answer (a pace confirmation, a refusal), and end it at once, so
  // the worker closes the player and listening resumes without waiting out its hold.
  const sayNow = useCallback(
    (text: string) => {
      clearAck();
      waiting.current = null;
      stream.current = null;
      const id = (streamId.current = ++speechId.current);
      dispatchRef.current({ type: 'llm-first-token', at: performance.now() });
      speakPart(id, text);
      send({ cmd: 'speak_end', id });
    },
    [send, speakPart, clearAck],
  );

  const dispatch = useCallback(
    (ev: TurnEvent) => {
      const before = state.current;
      const { state: next, actions } = step(before, ev);
      state.current = next;
      setTurn(next);
      if (next.metrics.totalMs !== undefined) setLastMetrics(next.metrics);
      // Back to idle after a turn: whatever the microphone heard meanwhile is not a new question.
      if (next.voiceOn && next.phase === 'idle' && (before.phase === 'speaking' || before.phase === 'thinking')) {
        send({ cmd: 'discard' });
      }
      for (const a of actions as TurnAction[]) {
        if (a.type === 'stop-recording') send({ cmd: 'finish', turn: ++turnId.current });
        else if (a.type === 'discard-recording') send({ cmd: 'discard' });
        else if (a.type === 'stop-speaking') send({ cmd: 'stop_speaking' });
        else if (a.type === 'gave-up') {
          // A question still waiting for the turn to be free is dropped, not sent minutes later.
          if (waiting.current && !waiting.current.started) waiting.current = null;
          notice.current('No answer came back in time, so I am listening again.');
        }
        else if (a.type === 'end-session') {
          // Nobody spoke: back to waiting for the wake phrase, with the microphone left open.
          send({ cmd: 'stop_speaking' });
          send({ cmd: alwaysOnRef.current ? 'rearm' : 'stop' });
          level.current = 0;
          waiting.current = null;
        }
        else if (a.type === 'ask' && paceIntent(a.text)) {
          // "Talk faster": done here, at once, without asking the model (which would only say it cannot).
          setHeard(a.text);
          const intent = paceIntent(a.text)!;
          pace.current = nextPace(pace.current, intent);
          try {
            localStorage.setItem('ctfdeck.voicePace', String(pace.current));
          } catch {
            /* not kept, still used */
          }
          askSeq.current++; // a question still waiting to be sent is older than this
          sayNow(intent === 'normal' ? 'Okay, back to my normal pace.' : intent === 'faster' ? 'Sure, is this better?' : 'Okay, I will slow down.');
        }
        else if (a.type === 'ask') {
          setHeard(a.text);
          const seq = ++askSeq.current;
          // The challenge and the last message are noted when the question is really sent (a question on the home
          // screen goes to a new challenge, made only then).
          waiting.current = { challengeId: here.current.challengeId, lastId: '', started: false, seq };
          const isCurrent = () => askSeq.current === seq && waiting.current?.seq === seq;
          // Speak the answer as it is written, one reply per id. The stream is created when the question is really
          // sent (below): pieces that arrive before that belong to an older reply and are ignored.
          stream.current = null;
          firstPiece.current = false;
          streamId.current = ++speechId.current;
          // If the answer is slow to start, say something short rather than leave silence (a person would).
          clearAck();
          ackTimer.current = setTimeout(() => {
            ackTimer.current = null;
            if (!firstPiece.current && waiting.current && state.current.voiceOn && !workingNow.current && state.current.phase === 'thinking') {
              const text = ACKNOWLEDGEMENTS[ackIndex.current++ % ACKNOWLEDGEMENTS.length];
              send({ cmd: 'speak', id: streamId.current, text, speed: 1.05 * pace.current });
            }
          }, 2500); // only when the answer is really slow (a local model loading): a filler before every answer grates
          // The question goes as you said it. The cut-off reply stays in the conversation, marked as interrupted.
          ask.current(
            a.text,
            (challengeId) => {
              if (!isCurrent()) return false; // a newer question, or you cut in while this one waited: never sent
              // Only now is the conversation as it will be when the answer comes: an older reply that was still being
              // stored while we waited for the turn must not be mistaken for this answer. A different challenge (a new
              // one made from the home screen) has no messages yet that this hook has seen.
              waiting.current = { challengeId, lastId: lastIdBefore(challengeId, here.current), started: true, seq };
              stream.current = new ReplyStream();
              return true;
            },
            isCurrent,
          ).then((ok) => {
            if (!isCurrent()) return; // a newer question took over: whatever happened to this one is not news
            if (typeof ok === 'string') sayNow(ok);
            else if (!ok) {
              notice.current('The question could not be sent. Try again in a moment.');
              sayNow('I could not send that. The reason is on screen.');
            }
          });
        }
      }
    },
    [send, sayNow],
  );
  const dispatchRef = useRef(dispatch);
  dispatchRef.current = dispatch;

  // Events from the worker.
  useEffect(() => {
    const stop = voiceApi.onEvent((e: VoiceEvent) => {
      const at = performance.now();
      const d = dispatchRef.current;
      switch (e.event) {
        case 'vad':
          if (e.speaking) spokeRef.current = true;
          d({ type: 'vad', speaking: e.speaking, at });
          break;
        case 'source':
          setMic(e.description);
          break;
        case 'mics':
          setMics(e.list);
          break;
        case 'muted':
          mutedRef.current = e.on;
          setMuted(e.on);
          break;
        case 'listening':
          setLive(true);
          rearmTries.current = 0; // the microphone is live again
          break;
        case 'ready':
          setWakePhrase(e.wake ?? null);
          break;
        case 'wake':
          // Heard "hey jarvis": a conversation starts, as if the microphone button had been pressed.
          setHeard('');
          setLive(true);
          waiting.current = null;
          heardSomething.current = true;
          d({ type: 'wake', at });
          break;
        case 'level':
          if (e.level > 0.15) heardSomething.current = true;
          // The microphone's own pace is a steadier clock than a timer: browsers slow timers in a window that is not in front.
          if (state.current.voiceOn && !mutedRef.current && at - lastTick.current >= 40) {
            lastTick.current = at;
            d({ type: 'tick', at });
          }
          if (state.current.phase !== 'speaking') level.current = e.level;
          break;
        case 'speech_level':
          if (state.current.phase === 'speaking') level.current = e.level;
          break;
        case 'transcript':
          // Only the transcript of the turn that was just finished counts.
          if (e.turn !== undefined && e.turn !== turnId.current) break;
          setHeard(e.text);
          d({ type: 'transcript', text: e.text, final: e.final, at });
          break;
        case 'speech_start':
          d({ type: 'tts-start', at });
          break;
        case 'interrupted': {
          // You cut in. The worker has already stopped talking and told us what had been said.
          // Only the reply it was speaking now is affected; an interruption of an older one is ignored here.
          if (e.id === streamId.current || e.id === 0) {
            clearAck();
            stream.current = null; // do not speak the rest of that reply
            // Stop it being written only while it is still being written. (Only the reply is cancelled, so a
            // running command or agent is never affected.)
            if (waiting.current !== null) cancelReply.current();
            waiting.current = null; // nor speak the stored copy of it when it arrives
          }
          d({ type: 'interrupted', at });
          break;
        }
        case 'speech_end':
          // The subtitle stays a moment after the last word, then goes.
          if (saidClear.current) clearTimeout(saidClear.current);
          saidClear.current = setTimeout(() => setSaid(''), 3500);
          if (e.interrupted) break; // 'interrupted' already told the turn what happened
          // While the answer is still coming, an acknowledgement ending is not the end of the turn.
          d(waiting.current !== null ? { type: 'filler-end', at } : { type: 'tts-end', at });
          break;
        case 'error':
          notice.current(e.message);
          break;
        case 'mic_lost':
          state.current = initialTurn();
          setTurn(state.current);
          setLive(false);
          level.current = 0;
          if (alwaysOnRef.current) {
            if (rearmTries.current === 0) notice.current('The microphone stopped (the headset may have disconnected). Reconnecting…');
            scheduleRearm();
          } else {
            notice.current('The microphone stopped (the headset may have disconnected). Voice is off.');
          }
          break;
        case 'exited':
          mutedRef.current = false; // a new engine starts unmuted
          setMuted(false);
          state.current = initialTurn();
          setTurn(state.current);
          setLive(false);
          if (alwaysOnRef.current) {
            if (rearmTries.current === 0) notice.current('The voice worker stopped. Restarting…');
            scheduleRearm();
          } else {
            notice.current('The voice worker stopped.');
          }
          break;
      }
    });
    return () => {
      stop.then((f) => f());
    };
  }, [level, scheduleRearm]);

  // Load the speech models as the app opens, so the first press of the microphone is heard at once.
  useEffect(() => {
    voiceApi
      .status()
      .then((s) => {
        if (!s.available) return;
        // The engine can outlive this window: a mute left from before must not silently deafen it.
        // Then, if left on last time, listen for the wake phrase as soon as the app opens.
        // A refusal (the app is locked) must not stop the listening that follows.
        return voiceApi.send({ cmd: 'unmute' }).catch(() => {}).then(() => voiceApi.send({ cmd: alwaysOnRef.current ? 'arm' : 'warm', ...(alwaysOnRef.current ? { mic: savedMic() } : {}) }));
      })
      .catch(() => {
        /* not the desktop app, or voice is not installed: nothing to warm */
      });
  }, []);

  // The turn timer: decides when you have finished speaking, and when you interrupt.
  useEffect(() => {
    if (!turn.voiceOn) return;
    const timer = setInterval(() => {
      if (!mutedRef.current) dispatchRef.current({ type: 'tick', at: performance.now() });
    }, 50);
    return () => clearInterval(timer);
  }, [turn.voiceOn]);

  // Speak the answer while it is still being written: each sentence goes out as soon as it is complete.
  const firstPiece = useRef(false);
  useEffect(() => {
    const stop = api.onReply((id, text) => {
      const w = waiting.current;
      const s = stream.current;
      if (!state.current.voiceOn || !w || !s || id !== w.challengeId) return;
      if (!firstPiece.current) {
        firstPiece.current = true;
        clearAck();
        dispatchRef.current({ type: 'llm-first-token', at: performance.now() });
      }
      for (const part of s.push(text)) speakPart(streamId.current, part);
    });
    return () => {
      stop.then((f) => f());
    };
  }, [send, speakPart, clearAck]);
  useEffect(() => {
    if (state.current.phase === 'idle' || state.current.phase === 'hearing') firstPiece.current = false;
  }, [turn.phase]);

  // The reply is stored: say whatever of it has not been said yet.
  const spokenFor = useRef<string | null>(null);
  useEffect(() => {
    const w = waiting.current;
    if (!state.current.voiceOn || w === null) return;
    // Still waiting for the turn to be free: an older reply must not be taken for the answer. (Nor is the challenge
    // known yet: a question from the home screen goes to a new one.)
    if (!w.started) return;
    // You moved to another challenge: that conversation's answer is not the one to speak.
    if (w.challengeId !== challengeId) {
      waiting.current = null;
      dispatchRef.current({ type: 'no-speech' });
      return;
    }
    const from = w.lastId ? messages.findIndex((m) => m.id === w.lastId) : -1;
    if (w.lastId && from < 0) return;
    // The answer is the first agent message after the question, not a later tool or agent message.
    const reply = messages.slice(from + 1).find((m) => m.role === 'agent');
    if (!reply || spokenFor.current === reply.id) return;
    if (/\(interrupted( before it said anything)?\)\s*$/.test(reply.text)) return; // what you cut off is not read out again
    spokenFor.current = reply.id;
    waiting.current = null;
    const live = stream.current;
    stream.current = null;
    if (live && live.started && !reply.isError) {
      // It was spoken as it arrived: only the rest (and the pointer to what is on screen) is left.
      const rest = live.finish(reply.text);
      for (const part of rest) speakPart(streamId.current, part);
      send({ cmd: 'speak_end', id: streamId.current });
      if (live.count === 0) dispatchRef.current({ type: 'no-speech' });
      return;
    }
    // Nothing arrived in pieces (or it failed): speak the stored message in one go.
    if (!firstPiece.current) dispatchRef.current({ type: 'llm-first-token', at: performance.now() });
    const text = reply.isError ? 'Something went wrong. The details are on screen.' : speakable(reply.text);
    if (!text) {
      dispatchRef.current({ type: 'no-speech' });
      return;
    }
    for (const part of sentences(text)) speakPart(streamId.current, part);
    send({ cmd: 'speak_end', id: streamId.current });
  }, [messages, challengeId, send]);

  // Tools and agents moving the orb to the side.
  const wasWorking = useRef(false);
  useEffect(() => {
    if (working && !wasWorking.current) dispatchRef.current({ type: 'task-start' });
    if (!working && wasWorking.current) dispatchRef.current({ type: 'task-end', at: performance.now() });
    wasWorking.current = working;
  }, [working]);

  const start = useCallback(async () => {
    try {
      const status = await voiceApi.status();
      if (!status.available) {
        notice.current(`Voice is not ready: ${status.reason ?? 'unknown reason'}.`);
        return;
      }
    } catch (e) {
      notice.current(`Voice is only available in the desktop app. ${e}`);
      return;
    }
    state.current = step(initialTurn(), { type: 'voice-on' }).state;
    setTurn(state.current);
    setLive(false);
    setHeard('');
    setSaid(''); // nothing from the last conversation
    waiting.current = null;
    heardSomething.current = false;
    // 'start' first: it launches the worker. A setting sent before it would have nothing to reach.
    send({ cmd: 'start' });
    send({ cmd: 'mics' });
    send({ cmd: 'barge_in', on: bargeIn, force: bargeForced() });
    send({ cmd: 'echo_cancel', on: echoCancel });
    // Silence for the first seconds usually means the wrong microphone, not a quiet room.
    setTimeout(() => {
      if (state.current.voiceOn && !heardSomething.current) {
        notice.current('I cannot hear anything yet. Check the microphone shown on screen is the one you are speaking into.');
      }
    }, 8000);
  }, [bargeIn, echoCancel, send]);

  const stop = useCallback(() => {
    spokeRef.current = false;
    if (greetTimer.current) clearTimeout(greetTimer.current);
    send({ cmd: 'stop_speaking' });
    // With always-on listening the microphone stays open and goes back to waiting for the wake phrase.
    send({ cmd: alwaysOnRef.current ? 'rearm' : 'stop' });
    // Mute belongs to this conversation. Unmuted after the line above, so it opens only as that asked.
    if (mutedRef.current) {
      mutedRef.current = false;
      setMuted(false);
      send({ cmd: 'unmute' });
    }
    state.current = step(state.current, { type: 'voice-off' }).state;
    setTurn(state.current);
    setLive(false);
    waiting.current = null;
    level.current = 0;
  }, [level, send]);

  useEffect(() => {
    liveRef.current = live;
  }, [live]);

  const greetTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  /** The opening line: say it, then listen a few seconds with no wake phrase. Silence just closes the microphone. */
  const greet = useCallback(
    async (text: string) => {
      if (state.current.voiceOn) return;
      spokeRef.current = false;
      await start();
      for (let i = 0; i < 75 && !liveRef.current && state.current.voiceOn; i++) await new Promise((r) => setTimeout(r, 200));
      if (!state.current.voiceOn) return;
      sayNow(text);
      // About 8 seconds after it has finished talking (its words take a few seconds themselves).
      const words = text.split(/\s+/).length;
      greetTimer.current = setTimeout(() => {
        if (state.current.voiceOn && !spokeRef.current && !mutedRef.current && state.current.phase !== 'thinking') stop();
      }, 8000 + words * 450);
    },
    [start, sayNow, stop],
  );

  const setAlwaysOn = useCallback(
    async (on: boolean) => {
      if (on) {
        try {
          const status = await voiceApi.status();
          if (!status.available) {
            notice.current(`Voice is not ready: ${status.reason ?? 'unknown reason'}.`);
            return;
          }
        } catch (e) {
          notice.current(`Always-on listening is only available in the desktop app. ${e}`);
          return;
        }
      }
      setAlwaysOnState(on);
      alwaysOnRef.current = on;
      try {
        localStorage.setItem('ctfdeck.alwaysOn', on ? '1' : '0');
      } catch {
        /* storage unavailable */
      }
      // Mid-conversation, the conversation finishes first: its end goes back to waiting for the phrase.
      if (on && !state.current.voiceOn) send({ cmd: 'arm' });
      // Turning it off in the middle of a conversation lets that conversation finish; the microphone closes at its end.
      else if (!state.current.voiceOn) send({ cmd: 'disarm' });
    },
    [send],
  );

  const setEchoCancel = useCallback(
    (on: boolean) => {
      setEchoCancelState(on);
      try {
        localStorage.setItem('ctfdeck.echoCancel', on ? '1' : '0');
      } catch {
        /* a remembered choice is a convenience only */
      }
      send({ cmd: 'echo_cancel', on });
    },
    [send],
  );
  const setBargeIn = useCallback(
    (on: boolean) => {
      setBargeInState(on);
      try {
        localStorage.setItem('ctfdeck.bargeIn', on ? '1' : '0');
      } catch {
        /* storage unavailable */
      }
      send({ cmd: 'barge_in', on, force: on });  // ticking it yourself means: even without a detected headset
    },
    [send],
  );

  const toggleMute = useCallback(() => {
    if (!state.current.voiceOn) return;
    const on = !mutedRef.current;
    mutedRef.current = on;
    setMuted(on);
    // Words half said when you muted are dropped, not sent.
    if (on && (state.current.phase === 'hearing' || state.current.phase === 'endpointing')) {
      state.current = step(initialTurn(), { type: 'voice-on' }).state;
      setTurn(state.current);
    }
    level.current = 0;
    if (!on) setLive(false);
    send({ cmd: on ? 'mute' : 'unmute' });
  }, [level, send]);

  /** The list is asked for each time it is opened: a headset may have connected since. */
  const listMics = useCallback(() => send({ cmd: 'mics' }), [send]);

  const pickMic = useCallback(
    (name: string) => {
      saveMic(name);
      setChosenMic(name);
      setMic('');
      if (!mutedRef.current) setLive(false);
      // Choosing a microphone must not switch listening on.
      if (state.current.voiceOn) send({ cmd: 'start' });
      else if (alwaysOnRef.current) send({ cmd: 'arm' });
    },
    [send],
  );

  /** One choice for how you hear it: headphones, or speakers with the echo taken out. */
  const setAudioMode = useCallback(
    (mode: 'headphones' | 'speakers') => {
      if (mode === 'headphones') {
        setBargeIn(true);
        setEchoCancel(false);
        return;
      }
      setEchoCancel(true);
      // Interrupting stays on, but only works once the echo is taken out: not forced.
      setBargeInState(true);
      try {
        localStorage.removeItem('ctfdeck.bargeIn');
      } catch {
        /* storage unavailable */
      }
      send({ cmd: 'barge_in', on: true, force: false });
    },
    [send, setBargeIn, setEchoCancel],
  );

  // Settings: the pace (the same one "talk faster" changes) and a sample in the chosen voice.
  const getPace = useCallback(() => pace.current, []);
  const setPace = useCallback((value: number) => {
    pace.current = Math.min(1.6, Math.max(0.7, value));
    try {
      localStorage.setItem('ctfdeck.voicePace', String(pace.current));
    } catch {
      /* not kept, still used */
    }
  }, []);
  const preview = useCallback(() => {
    if (state.current.voiceOn) return notice.current('End the conversation first, then try the voice.');
    send({ cmd: 'stop_speaking' }); // "stop" silences every id used so far, so the sample takes a new one
    const id = ++speechId.current;
    send({ cmd: 'speak', id, text: 'Hello. This is how I will sound when I read my answers to you.', speed: pace.current });
    send({ cmd: 'speak_end', id });
  }, [send]);

  return {
    getPace,
    setPace,
    preview,
    voiceOn: turn.voiceOn,
    phase: turn.phase,
    // Until the microphone is live, say so: it is not listening yet, and nothing said now is heard.
    orbState: turn.voiceOn && !live && !muted ? ('connecting' as const) : orbFor(turn.phase),
    caption: muted && turn.phase !== 'speaking' && turn.phase !== 'thinking' ? 'Microphone muted' : turn.voiceOn && !live && !muted ? 'Getting ready… wait a moment' : CAPTIONS[turn.phase],
    muted,
    toggleMute,
    mics,
    chosenMic,
    pickMic,
    listMics,
    setAudioMode,
    live,
    heard,
    said,
    mic,
    mood,
    alwaysOn,
    setAlwaysOn,
    wakePhrase,
    metrics: lastMetrics,
    bargeIn,
    setBargeIn,
    echoCancel,
    setEchoCancel,
    start,
    stop,
    greet,
  };
}
