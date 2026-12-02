// The lock's own commands. They always run on this computer, never on a paired host.
import { emit } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { lockChanged, type AuthStatus } from './lockState';

const call = <T>(command: string, args: Record<string, unknown> = {}) => invoke<T>('call', { command, args });

export const authApi = {
  status: () => call<AuthStatus>('auth_status'),
  /** Real input in the window. Never call this from a timer. */
  activity: () => call<null>('auth_activity'),
  unlock: (passphrase: string) => call<AuthStatus>('unlock', { passphrase }),
  setPassphrase: (passphrase: string) => call<AuthStatus>('set_passphrase', { passphrase }),
  changePassphrase: (old: string, next: string) => call<AuthStatus>('change_passphrase', { old, new: next }),
  setIdleMinutes: (minutes: number) => call<AuthStatus>('set_idle_minutes', { minutes }),
  lock: async () => {
    try {
      await call<AuthStatus>('lock');
    } finally {
      lockChanged();
    }
  },
};

/** On locking: nothing more is said, the floating orb goes away, and the microphone goes back to waiting for the
 * wake phrase (or closes). Rust refuses anything more while locked; this only tidies what was already running. */
export function quietVoice(): void {
  let alwaysOn = false;
  try {
    alwaysOn = localStorage.getItem('ctfdeck.alwaysOn') === '1';
  } catch {
    /* no storage */
  }
  const send = (command: Record<string, unknown>) => invoke('voice_send', { command }).catch(() => {});
  send({ cmd: 'stop_speaking' });
  send({ cmd: 'discard' });
  send({ cmd: alwaysOn ? 'rearm' : 'stop' });
  emit('overlay-state', { state: 'listening', caption: '', visible: false }).catch(() => {});
  invoke('overlay_hide', { delayMs: 0 }).catch(() => {});
}
