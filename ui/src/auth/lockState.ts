// The app lock, as the window sees it. Pure helpers only: no Tauri import, so the tests run in node.
// The lock itself is enforced in Rust (crates/service/src/auth.rs); this only shows it.

export type LockPhase = 'setup' | 'locked' | 'unlocked' | 'broken';

export interface AuthStatus {
  state: LockPhase;
  /** Why it locked: Phantom's own words (idle, on demand, a guard rule). */
  reason: string;
  failures: number;
  /** Seconds before the next attempt is checked. */
  wait_s: number;
  idle_minutes: number;
  /** The terminal command that removes a forgotten passphrase. */
  recovery: string;
}

/** Rust starts every refusal because of the lock with this. */
export const LOCKED_PREFIX = 'locked:';

export function isLockedError(e: unknown): boolean {
  const text = typeof e === 'string' ? e : e instanceof Error ? e.message : '';
  return text.startsWith(LOCKED_PREFIX);
}

export const MIN_PASSPHRASE = 8;

/** What is wrong with a new passphrase and its confirmation, or null when it can be used. */
export function passphraseProblem(passphrase: string, confirm: string): string | null {
  if ([...passphrase].length < MIN_PASSPHRASE) return `Use at least ${MIN_PASSPHRASE} characters.`;
  if (passphrase !== confirm) return 'The two passphrases differ.';
  return null;
}

/** "45 s", "2 min 5 s", "15 min". */
export function formatWait(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  const rest = s % 60;
  return rest ? `${m} min ${rest} s` : `${m} min`;
}

/** Real input counts as activity at most this often, so typing does not flood the backend. */
export const ACTIVITY_EVERY_MS = 15_000;

/** Whether input at `now` should be reported, given the last report at `last`. */
export function shouldReport(last: number, now: number): boolean {
  return now - last >= ACTIVITY_EVERY_MS;
}

export function lockedMessage(status: AuthStatus): string {
  const r = status.reason;
  if (!r || r === 'started') return 'Phantom is locked.';
  if (r.startsWith('idle')) return `Locked after ${status.idle_minutes} min without input.`;
  if (r === 'locked on demand') return 'Locked.';
  return `Locked: ${r}.`;
}

// Anyone (the title bar button, the call wrapper) can tell the gate to look again at once.
type Listener = () => void;
const listeners = new Set<Listener>();

export function onLockChange(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function lockChanged(): void {
  for (const l of [...listeners]) l();
}
