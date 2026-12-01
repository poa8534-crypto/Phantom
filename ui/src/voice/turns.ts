// Turn-taking for a voice conversation.
//
// The pipeline is: voice activity detection (VAD) finds speech, speech-to-text
// (STT) writes it down, the model answers, text-to-speech (TTS) says it. This is
// the decision logic around that pipeline, with no audio in it, so it can be
// tested: it takes events (speech started, speech stopped, transcript, first
// token, audio started ...) and says what phase the conversation is in, what
// the orb and the screen should do, and what the audio side must do next.

export type TurnPhase =
  | 'idle' // voice is on, nobody is talking
  | 'hearing' // you are speaking
  | 'endpointing' // you went quiet; waiting to be sure you are done
  | 'transcribing' // speech is being turned into text
  | 'thinking' // the model is answering
  | 'working' // tools or agents are running
  | 'speaking'; // the assistant is talking

export interface TurnConfig {
  /** Silence after speech before the turn counts as finished. */
  minSilenceMs: number;
  /** Shorter speech than this is noise (a cough, a click) and is ignored. */
  minSpeechMs: number;
  /** One turn is cut off after this long, so a stuck microphone cannot record forever. */
  maxUtteranceMs: number;
  /** Waiting this long for a transcript or an answer gives up, so voice never stays deaf. */
  maxWaitMs: number;
  /** After a wake-up, this long without anyone speaking ends the session and goes back to waiting for the phrase. */
  followUpMs: number;
  /** Speech this long while the assistant talks interrupts it. */
  bargeInMs: number;
}

export const DEFAULT_CONFIG: TurnConfig = { minSilenceMs: 300, minSpeechMs: 250, maxUtteranceMs: 30_000, maxWaitMs: 90_000, followUpMs: 8_000, bargeInMs: 200 };

export interface TurnMetrics {
  /** Speech stopped until the transcript was ready. */
  sttMs?: number;
  /** Transcript ready until the first words of the answer. */
  llmFirstTokenMs?: number;
  /** First words until the first sound was played. */
  ttsFirstAudioMs?: number;
  /** You stopped talking until you heard the answer start. */
  totalMs?: number;
}

export interface TurnState {
  phase: TurnPhase;
  voiceOn: boolean;
  speechStartedAt?: number;
  lastSpeechAt?: number;
  /** When a candidate interruption began, while the assistant is speaking. */
  interruptingSince?: number;
  speechEndedAt?: number;
  transcriptAt?: number;
  firstTokenAt?: number;
  metrics: TurnMetrics;
  transcript: string;
  /** Tools and agents running now; the phase is 'working' while this is above zero. */
  tasks: number;
  /** A question was sent and its answer has not arrived. Only then does a finished task mean 'thinking'. */
  questionPending: boolean;
  /** When the wait for a transcript or an answer began, for the watchdog. */
  waitingSince?: number;
  /** The session began with the wake phrase, so it ends by itself when nobody speaks. */
  autoEnd: boolean;
  idleSince?: number;
}

export type TurnEvent =
  | { type: 'voice-on' }
  /** The wake phrase was heard. */
  | { type: 'wake'; at: number }
  | { type: 'voice-off' }
  | { type: 'vad'; speaking: boolean; at: number }
  | { type: 'tick'; at: number }
  | { type: 'transcript'; text: string; final: boolean; at: number }
  | { type: 'llm-first-token'; at: number }
  | { type: 'llm-done'; at: number }
  /** The reply has nothing that can be said aloud (only code, or an error). */
  | { type: 'no-speech' }
  | { type: 'task-start' }
  | { type: 'task-end'; at: number }
  | { type: 'tts-start'; at: number }
  | { type: 'tts-end'; at: number }
  /** The worker stopped the assistant because you started talking over it. */
  | { type: 'interrupted'; at: number }
  /** A short acknowledgement ended while the real answer is still being written. */
  | { type: 'filler-end'; at: number };

/** What the audio side must do as a result of an event. */
export type TurnAction =
  | { type: 'stop-recording' } // you are done: transcribe what was recorded
  | { type: 'discard-recording' } // it was noise
  | { type: 'stop-speaking' } // you interrupted
  | { type: 'ask'; text: string } // send this to the model
  | { type: 'gave-up' } // nothing came back in time: the interface should say so
  | { type: 'end-session' }; // nobody spoke for a while: back to waiting for the wake phrase

export const initialTurn = (): TurnState => ({ phase: 'idle', voiceOn: false, metrics: {}, transcript: '', tasks: 0, questionPending: false, autoEnd: false });

const settle = (s: TurnState): TurnState => ({
  ...s,
  phase: s.voiceOn ? (s.tasks > 0 ? 'working' : 'idle') : 'idle',
  questionPending: false,
  waitingSince: undefined,
});

export function step(state: TurnState, ev: TurnEvent, cfg: TurnConfig = DEFAULT_CONFIG): { state: TurnState; actions: TurnAction[] } {
  const actions: TurnAction[] = [];
  let s = state;

  switch (ev.type) {
    case 'voice-on':
      s = { ...initialTurn(), voiceOn: true };
      break;
    case 'wake':
      s = { ...initialTurn(), voiceOn: true, autoEnd: true, idleSince: ev.at };
      break;
    case 'voice-off':
      s = initialTurn();
      break;
  }
  if (!s.voiceOn) return { state: s, actions };

  switch (ev.type) {
    case 'vad': {
      if (ev.speaking) {
        if (s.phase === 'speaking') {
          // Interrupting is decided by the worker, next to the audio: it dips its voice at once and stops after a
          // moment of clear speech, then reports `interrupted`. A cough never gets that far, so nothing to do here.
          s = { ...s };
        } else if (s.phase === 'idle' || s.phase === 'working' || s.phase === 'endpointing') {
          s = { ...s, phase: 'hearing', speechStartedAt: s.speechStartedAt ?? ev.at, lastSpeechAt: ev.at };
        } else if (s.phase === 'hearing') {
          s = { ...s, lastSpeechAt: ev.at };
        }
      } else if (s.phase === 'speaking') {
        s = { ...s, interruptingSince: undefined };
      } else if (s.phase === 'hearing') {
        s = { ...s, phase: 'endpointing', lastSpeechAt: ev.at };
      }
      break;
    }
    case 'tick': {
      // A session that began with the wake phrase ends by itself when nobody speaks for a while.
      if (s.autoEnd) {
        if (s.phase === 'idle') {
          const since = s.idleSince ?? ev.at;
          if (ev.at - since >= cfg.followUpMs) {
            actions.push({ type: 'end-session' });
            return { state: initialTurn(), actions };
          }
          s = { ...s, idleSince: since };
        } else if (s.idleSince !== undefined) {
          s = { ...s, idleSince: undefined };
        }
      }
      // Never stay deaf: a transcript or an answer that does not come ends the wait.
      if ((s.phase === 'transcribing' || s.phase === 'thinking') && s.waitingSince !== undefined && ev.at - s.waitingSince >= cfg.maxWaitMs) {
        actions.push({ type: 'gave-up' });
        s = settle(s);
      }
      if ((s.phase === 'hearing' || s.phase === 'endpointing') && s.speechStartedAt !== undefined) {
        const talked = (s.lastSpeechAt ?? s.speechStartedAt) - s.speechStartedAt;
        if (s.phase === 'endpointing' && ev.at - (s.lastSpeechAt ?? ev.at) >= cfg.minSilenceMs) {
          if (talked < cfg.minSpeechMs) {
            actions.push({ type: 'discard-recording' });
            s = { ...settle(s), speechStartedAt: undefined, lastSpeechAt: undefined };
          } else {
            actions.push({ type: 'stop-recording' });
            s = { ...s, phase: 'transcribing', speechEndedAt: s.lastSpeechAt, speechStartedAt: undefined, waitingSince: ev.at, metrics: {} };
          }
        } else if (ev.at - s.speechStartedAt >= cfg.maxUtteranceMs) {
          actions.push({ type: 'stop-recording' });
          s = { ...s, phase: 'transcribing', speechEndedAt: ev.at, speechStartedAt: undefined, waitingSince: ev.at, metrics: {} };
        }
      }
      break;
    }
    case 'transcript': {
      if (s.phase !== 'transcribing') break;
      if (!ev.final) {
        s = { ...s, transcript: ev.text };
        break;
      }
      const text = ev.text.trim();
      if (!text) {
        s = { ...settle(s), transcript: '' };
        break;
      }
      s = {
        ...s,
        phase: 'thinking',
        transcript: text,
        transcriptAt: ev.at,
        questionPending: true,
        waitingSince: ev.at,
        metrics: { sttMs: s.speechEndedAt === undefined ? undefined : ev.at - s.speechEndedAt },
      };
      actions.push({ type: 'ask', text });
      break;
    }
    case 'llm-first-token':
      if (s.phase === 'thinking') {
        s = { ...s, firstTokenAt: ev.at, metrics: { ...s.metrics, llmFirstTokenMs: s.transcriptAt === undefined ? undefined : ev.at - s.transcriptAt } };
      }
      break;
    case 'task-start':
      s = { ...s, tasks: s.tasks + 1, phase: s.phase === 'hearing' || s.phase === 'endpointing' ? s.phase : 'working' };
      break;
    case 'task-end': {
      const tasks = Math.max(0, s.tasks - 1);
      s = { ...s, tasks };
      // Back to waiting for the answer only if a question is out. A command approved by hand has no answer to wait for.
      if (tasks === 0 && s.phase === 'working') s = s.questionPending ? { ...s, phase: 'thinking', waitingSince: ev.at } : settle(s);
      break;
    }
    case 'tts-start': {
      const m: TurnMetrics = { ...s.metrics };
      if (s.firstTokenAt !== undefined) m.ttsFirstAudioMs = ev.at - s.firstTokenAt;
      if (s.speechEndedAt !== undefined) m.totalMs = ev.at - s.speechEndedAt;
      // If you have started talking, your turn is not overwritten by a sentence that was already on its way.
      s = { ...s, phase: s.phase === 'hearing' ? 'hearing' : 'speaking', metrics: m, interruptingSince: undefined, questionPending: s.phase === 'hearing' ? s.questionPending : false, waitingSince: s.phase === 'hearing' ? s.waitingSince : undefined };
      break;
    }
    case 'filler-end':
      // It said "let me see" and the answer is not here yet: back to waiting for it, not to idle.
      if (s.phase === 'speaking') s = { ...s, phase: 'thinking', questionPending: true, waitingSince: ev.at, interruptingSince: undefined };
      break;
    case 'interrupted':
      // You cut in: it has stopped, and you are speaking. Straight to listening, no waiting for it to finish.
      if (s.phase === 'speaking' || s.phase === 'thinking') {
        s = { ...s, phase: 'hearing', speechStartedAt: ev.at, lastSpeechAt: ev.at, interruptingSince: undefined, questionPending: false, waitingSince: undefined, transcript: '', metrics: {} };
      }
      break;
    case 'tts-end':
      if (s.phase === 'speaking') s = { ...settle(s), interruptingSince: undefined };
      break;
    case 'no-speech':
      if (s.phase === 'thinking') s = settle(s);
      break;
    case 'llm-done':
      // A reply with nothing to say aloud ends the turn without any speech.
      if (s.phase === 'thinking' && s.firstTokenAt === undefined) s = settle(s);
      break;
  }
  return { state: s, actions };
}

/** The orb's look for a phase. */
export function orbFor(phase: TurnPhase): 'idle' | 'listening' | 'thinking' | 'speaking' {
  switch (phase) {
    case 'hearing':
    case 'endpointing':
      return 'listening';
    case 'transcribing':
    case 'thinking':
    case 'working':
      return 'thinking';
    case 'speaking':
      return 'speaking';
    default:
      return 'idle';
  }
}

/** Where the orb is: the whole screen while you talk, the side while work is running. */
export function stageFor(state: TurnState): 'hidden' | 'takeover' | 'dock' {
  if (!state.voiceOn) return state.tasks > 0 ? 'dock' : 'hidden';
  return state.phase === 'working' || state.tasks > 0 ? 'dock' : 'takeover';
}
