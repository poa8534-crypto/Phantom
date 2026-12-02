// The interface's side of the voice worker. The microphone, the speaker and the
// speech models live in a separate process that the desktop app starts; this is
// how the screen talks to it.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** What the worker reports. */
export type VoiceEvent =
  | { event: 'ready'; stt: string; voice: string; wake?: string | null; load_ms?: number }
  /** The wake phrase was heard. */
  | { event: 'wake'; phrase: string; score: number }
  | { event: 'mode'; mode: 'wake' | 'talk' }
  /** The microphone is live. Timings in milliseconds, for finding where the start-up time goes. */
  | { event: 'listening'; mode?: 'wake' | 'talk'; first_audio_ms: number; pick_ms?: number; profile_switch_ms?: number; setup_ms?: number }
  | { event: 'source'; name: string; description: string }
  | { event: 'vad'; speaking: boolean }
  | { event: 'level'; level: number }
  | { event: 'transcript'; text: string; final: boolean; turn?: number; ms?: number }
  | { event: 'speech_start'; id: number }
  | { event: 'speech_level'; level: number }
  | { event: 'speech_end'; id: number; interrupted: boolean }
  /** You cut in while it was speaking: what had actually been said of that reply. */
  | { event: 'interrupted'; id: number; spoken_text: string }
  | { event: 'error'; message: string }
  | { event: 'mic_lost' }
  | { event: 'muted'; on: boolean }
  | { event: 'mics'; list: { name: string; label: string }[] }
  | { event: 'exited' };

/** What the worker is told. */
export type VoiceCommand =
  | { cmd: 'warm' }
  | { cmd: 'arm'; mic?: string }
  | { cmd: 'rearm'; mic?: string }
  | { cmd: 'disarm' }
  | { cmd: 'start'; mic?: string }
  | { cmd: 'mute' }
  | { cmd: 'unmute' }
  | { cmd: 'mics' }
  | { cmd: 'stop' }
  | { cmd: 'finish'; turn: number }
  | { cmd: 'discard' }
  | { cmd: 'speak'; id: number; text: string; speed?: number; pitch?: number; voice?: string }
  | { cmd: 'speak_end'; id: number }
  | { cmd: 'stop_speaking' }
  | { cmd: 'barge_in'; on: boolean; force?: boolean }
  | { cmd: 'echo_cancel'; on: boolean }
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
