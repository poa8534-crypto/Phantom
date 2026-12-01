// The interface's side of the voice worker. The microphone, the speaker and the
// speech models live in a separate process that the desktop app starts; this is
// how the screen talks to it.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** What the worker reports. */
export type VoiceEvent =
  | { event: 'ready'; stt: string; voice: string }
  | { event: 'source'; name: string; description: string }
  | { event: 'vad'; speaking: boolean }
  | { event: 'level'; level: number }
  | { event: 'transcript'; text: string; final: boolean; turn?: number; ms?: number }
  | { event: 'speech_start'; id: number }
  | { event: 'speech_level'; level: number }
  | { event: 'speech_end'; id: number; interrupted: boolean }
  | { event: 'error'; message: string }
  | { event: 'mic_lost' }
  | { event: 'exited' };

/** What the worker is told. */
export type VoiceCommand =
  | { cmd: 'start' }
  | { cmd: 'stop' }
  | { cmd: 'finish'; turn: number }
  | { cmd: 'discard' }
  | { cmd: 'speak'; id: number; text: string }
  | { cmd: 'stop_speaking' }
  | { cmd: 'barge_in'; on: boolean }
  | { cmd: 'quit' };

export interface VoiceStatus {
  available: boolean;
  /** Why voice cannot be used, when it cannot. */
  reason: string | null;
  running: boolean;
}

export const voiceApi = {
  status: () => invoke<VoiceStatus>('voice_status'),
  send: (command: VoiceCommand) => invoke<void>('voice_send', { command }),
  onEvent: (handler: (e: VoiceEvent) => void) => listen<VoiceEvent>('voice', (e) => handler(e.payload)),
};
