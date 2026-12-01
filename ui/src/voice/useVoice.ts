// Voice conversation: connects the worker (microphone and speaker) to the turn
// logic, the "speak only prose" filter and the app.
import { useCallback, useEffect, useRef, useState, type MutableRefObject } from 'react';
import { speakable, sentences } from './speakable';
import { initialTurn, orbFor, step, type TurnAction, type TurnEvent, type TurnMetrics, type TurnPhase, type TurnState } from './turns';
import { voiceApi, type VoiceCommand, type VoiceEvent } from './client';
import type { ChatMessage } from '../types';

interface Options {
  /** Send a question to the assistant. Resolves false if it could not be sent. */
  onAsk: (text: string) => Promise<boolean>;
  /** Show a message to the user. */
  onNotice: (message: string) => void;
  /** The open challenge, and its conversation, to find the reply to speak. */
  challengeId: string;
  messages: ChatMessage[];
  /** True while a tool or an agent is running. */
  working: boolean;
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
}

export function useVoice({ onAsk, onNotice, challengeId, messages, working, level }: Options) {
  const [turn, setTurn] = useState<TurnState>(initialTurn);
  const [heard, setHeard] = useState('');
  const [bargeIn, setBargeInState] = useState(() => {
    try {
      return localStorage.getItem('ctfdeck.bargeIn') === '1';
    } catch {
      return false;
    }
  });
  const [lastMetrics, setLastMetrics] = useState<TurnMetrics | null>(null);
  const [mic, setMic] = useState('');
  // Always listening for the wake phrase. Nothing is recorded or transcribed until it is heard.
  const [alwaysOn, setAlwaysOnState] = useState(() => {
    try {
      return localStorage.getItem('ctfdeck.alwaysOn') === '1';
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

  const state = useRef(turn);
  const waiting = useRef<Waiting | null>(null);
  const speechId = useRef(0);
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
    queue.current = queue.current.then(() => voiceApi.send(cmd)).catch((e) => notice.current(String(e)));
  }, []);

  // The microphone was lost (the headset's link stalled, the worker died). With always-on listening, keep
  // trying to start again, slower each time, instead of leaving the switch lit while nothing is listening.
  const scheduleRearm = useCallback(() => {
    if (!alwaysOnRef.current) return;
    if (rearmTimer.current !== null) clearTimeout(rearmTimer.current);
    const delays = [1500, 3000, 6000, 12000, 20000];
    const tries = rearmTries.current;
    if (tries >= delays.length) {
      notice.current('Could not get the microphone back. Turn "Hey Jarvis" off and on to try again.');
      return;
    }
    rearmTries.current = tries + 1;
    rearmTimer.current = setTimeout(() => {
      rearmTimer.current = null;
      if (alwaysOnRef.current && !state.current.voiceOn) send({ cmd: 'arm' });
      else if (alwaysOnRef.current) scheduleRearm(); // in a conversation: try again afterwards
    }, delays[tries]);
  }, [send]);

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
        else if (a.type === 'gave-up') notice.current('No answer came back in time, so I am listening again.');
        else if (a.type === 'end-session') {
          // Nobody spoke: back to waiting for the wake phrase, with the microphone left open.
          send({ cmd: 'stop_speaking' });
          send({ cmd: alwaysOnRef.current ? 'rearm' : 'stop' });
          level.current = 0;
          waiting.current = null;
        }
        else if (a.type === 'ask') {
          setHeard(a.text);
          const { challengeId: id, messages: now } = here.current;
          waiting.current = { challengeId: id, lastId: now[now.length - 1]?.id ?? '' };
          ask.current(a.text).then((ok) => {
            if (!ok) {
              waiting.current = null;
              dispatchRef.current({ type: 'no-speech' });
              notice.current('The question could not be sent. Try again in a moment.');
            }
          });
        }
      }
    },
    [send],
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
          d({ type: 'vad', speaking: e.speaking, at });
          break;
        case 'source':
          setMic(e.description);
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
          if (state.current.voiceOn && at - lastTick.current >= 40) {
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
        case 'speech_end':
          d({ type: 'tts-end', at });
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
        // Left on last time: listen for the wake phrase as soon as the app opens.
        return voiceApi.send({ cmd: alwaysOnRef.current ? 'arm' : 'warm' });
      })
      .catch(() => {
        /* not the desktop app, or voice is not installed: nothing to warm */
      });
  }, []);

  // The turn timer: decides when you have finished speaking, and when you interrupt.
  useEffect(() => {
    if (!turn.voiceOn) return;
    const timer = setInterval(() => dispatchRef.current({ type: 'tick', at: performance.now() }), 50);
    return () => clearInterval(timer);
  }, [turn.voiceOn]);

  // Speak the answer to the question that was asked, once it is written.
  const spokenFor = useRef<string | null>(null);
  useEffect(() => {
    const w = waiting.current;
    if (!state.current.voiceOn || w === null) return;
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
    spokenFor.current = reply.id;
    waiting.current = null;
    dispatchRef.current({ type: 'llm-first-token', at: performance.now() });
    const text = reply.isError ? 'Something went wrong. The details are on screen.' : speakable(reply.text);
    if (!text) {
      dispatchRef.current({ type: 'no-speech' });
      return;
    }
    const id = ++speechId.current;
    // One command per sentence, so the first can start while the others are made.
    for (const part of sentences(text)) send({ cmd: 'speak', id, text: part });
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
    waiting.current = null;
    heardSomething.current = false;
    // 'start' first: it launches the worker. A setting sent before it would have nothing to reach.
    send({ cmd: 'start' });
    send({ cmd: 'barge_in', on: bargeIn });
    // Silence for the first seconds usually means the wrong microphone, not a quiet room.
    setTimeout(() => {
      if (state.current.voiceOn && !heardSomething.current) {
        notice.current('I cannot hear anything yet. Check the microphone shown on screen is the one you are speaking into.');
      }
    }, 8000);
  }, [bargeIn, send]);

  const stop = useCallback(() => {
    send({ cmd: 'stop_speaking' });
    // With always-on listening the microphone stays open and goes back to waiting for the wake phrase.
    send({ cmd: alwaysOnRef.current ? 'rearm' : 'stop' });
    state.current = step(state.current, { type: 'voice-off' }).state;
    setTurn(state.current);
    setLive(false);
    waiting.current = null;
    level.current = 0;
  }, [level, send]);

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

  const setBargeIn = useCallback(
    (on: boolean) => {
      setBargeInState(on);
      try {
        localStorage.setItem('ctfdeck.bargeIn', on ? '1' : '0');
      } catch {
        /* storage unavailable */
      }
      send({ cmd: 'barge_in', on });
    },
    [send],
  );

  return {
    voiceOn: turn.voiceOn,
    phase: turn.phase,
    // Until the microphone is live, say so: it is not listening yet, and nothing said now is heard.
    orbState: turn.voiceOn && !live ? ('connecting' as const) : orbFor(turn.phase),
    caption: turn.voiceOn && !live ? 'Getting ready… wait a moment' : CAPTIONS[turn.phase],
    live,
    heard,
    mic,
    alwaysOn,
    setAlwaysOn,
    wakePhrase,
    metrics: lastMetrics,
    bargeIn,
    setBargeIn,
    start,
    stop,
  };
}
