// Voice conversation: connects the worker (microphone and speaker) to the turn
// logic, the "speak only prose" filter and the app.
import { useCallback, useEffect, useRef, useState, type MutableRefObject } from 'react';
import { speakable, sentences } from './speakable';
import { initialTurn, orbFor, step, type TurnAction, type TurnEvent, type TurnMetrics, type TurnPhase, type TurnState } from './turns';
import { voiceApi, type VoiceEvent } from './client';
import type { ChatMessage } from '../types';

interface Options {
  /** Send a question to the assistant. Resolves false if it could not be sent. */
  onAsk: (text: string) => Promise<boolean>;
  /** Show a message to the user. */
  onNotice: (message: string) => void;
  /** The conversation of the open challenge, to find the reply to speak. */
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

export function useVoice({ onAsk, onNotice, messages, working, level }: Options) {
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
  const heardSomething = useRef(false);

  const state = useRef(turn);
  const waitingFor = useRef<string | null>(null); // the last message id when a question was asked
  const speechId = useRef(0);
  const ask = useRef(onAsk);
  const notice = useRef(onNotice);
  ask.current = onAsk;
  notice.current = onNotice;

  const send = useCallback((cmd: Parameters<typeof voiceApi.send>[0]) => {
    voiceApi.send(cmd).catch((e) => notice.current(String(e)));
  }, []);

  const dispatch = useCallback(
    (ev: TurnEvent) => {
      const { state: next, actions } = step(state.current, ev);
      state.current = next;
      setTurn(next);
      if (next.metrics.totalMs !== undefined) setLastMetrics(next.metrics);
      for (const a of actions as TurnAction[]) {
        if (a.type === 'stop-recording') send({ cmd: 'finish' });
        else if (a.type === 'discard-recording') send({ cmd: 'discard' });
        else if (a.type === 'stop-speaking') send({ cmd: 'stop_speaking' });
        else if (a.type === 'ask') {
          setHeard(a.text);
          waitingFor.current = messages[messages.length - 1]?.id ?? '';
          ask.current(a.text).then((ok) => {
            if (!ok) {
              waitingFor.current = null;
              dispatch({ type: 'no-speech' });
              notice.current('The question could not be sent. Try again in a moment.');
            }
          });
        }
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [send, messages],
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
        case 'level':
          if (e.level > 0.15) heardSomething.current = true;
          if (state.current.phase !== 'speaking') level.current = e.level;
          break;
        case 'speech_level':
          if (state.current.phase === 'speaking') level.current = e.level;
          break;
        case 'transcript':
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
        case 'exited':
          state.current = initialTurn();
          setTurn(state.current);
          notice.current('The voice worker stopped.');
          break;
      }
    });
    return () => {
      stop.then((f) => f());
    };
  }, [level]);

  // The turn timer: decides when you have finished speaking.
  useEffect(() => {
    if (!turn.voiceOn) return;
    const timer = setInterval(() => dispatchRef.current({ type: 'tick', at: performance.now() }), 50);
    return () => clearInterval(timer);
  }, [turn.voiceOn]);

  // First words of a reply, for the latency figures.
  const firstToken = useRef(false);
  useEffect(() => {
    if (turn.phase !== 'thinking') firstToken.current = false;
  }, [turn.phase]);

  // Speak the reply once it is written.
  const spokenFor = useRef<string | null>(null);
  useEffect(() => {
    if (!state.current.voiceOn || waitingFor.current === null) return;
    const last = messages[messages.length - 1];
    if (!last || last.id === waitingFor.current || last.role === 'operator' || spokenFor.current === last.id) return;
    spokenFor.current = last.id;
    waitingFor.current = null;
    if (!firstToken.current) dispatchRef.current({ type: 'llm-first-token', at: performance.now() });
    const text = last.isError ? 'Something went wrong. The details are on screen.' : speakable(last.text);
    if (!text) {
      dispatchRef.current({ type: 'no-speech' });
      return;
    }
    const id = ++speechId.current;
    // One command per sentence, so the first can start while the others are made.
    for (const part of sentences(text)) send({ cmd: 'speak', id, text: part });
  }, [messages, send]);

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
    setHeard('');
    heardSomething.current = false;
    send({ cmd: 'barge_in', on: bargeIn });
    send({ cmd: 'start' });
    // Silence for the first seconds usually means the wrong microphone, not a quiet room.
    setTimeout(() => {
      if (state.current.voiceOn && !heardSomething.current) {
        notice.current('I cannot hear anything yet. Check the microphone shown on screen is the one you are speaking into.');
      }
    }, 8000);
  }, [bargeIn, send]);

  const stop = useCallback(() => {
    send({ cmd: 'stop_speaking' });
    send({ cmd: 'stop' });
    state.current = step(state.current, { type: 'voice-off' }).state;
    setTurn(state.current);
    level.current = 0;
  }, [level, send]);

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
    orbState: orbFor(turn.phase),
    caption: CAPTIONS[turn.phase],
    heard,
    mic,
    metrics: lastMetrics,
    bargeIn,
    setBargeIn,
    start,
    stop,
  };
}
