// What the right bar says is happening, and what is waiting for you.
import type { Challenge, FlagRecord } from '../types';

export interface Activity {
  /** The model is writing a reply. */
  thinking: boolean;
  /** A tool or the agents are at work. */
  running: boolean;
  runningTool: boolean;
  approving: boolean;
  fetching: boolean;
}

/** One line for what is going on, or null when nothing is. */
export function activityLabel(a: Activity): string | null {
  if (a.approving || (a.running && a.runningTool)) return 'Running a command';
  if (a.running) return 'Working';
  if (a.thinking) return 'The model is replying';
  if (a.fetching) return 'Fetching a page';
  return null;
}

export interface Waiting {
  id: string;
  command: string;
  /** Where its Approve button is. */
  where: 'chat' | 'plan';
}

/** Commands that will not run until you say yes. */
export function waitingFor(challenge: Pick<Challenge, 'messages' | 'experiments'>): Waiting[] {
  const chat: Waiting[] = challenge.messages.flatMap((m) =>
    m.approval?.status === 'pending' ? [{ id: m.approval.id, command: m.approval.commandPreview, where: 'chat' as const }] : [],
  );
  const plan: Waiting[] = challenge.experiments
    .filter((e) => e.status === 'pending' && !chat.some((c) => c.id === e.id))
    .map((e) => ({ id: e.id, command: e.command, where: 'plan' as const }));
  return [...chat, ...plan];
}

/** The last line a running command printed. */
export const lastLine = (text: string) => text.trim().split('\n').filter(Boolean).pop()?.slice(0, 120) ?? '';

const ORDER: Record<FlagRecord['state'], number> = { submitted: 0, verified: 1, candidate: 2, rejected: 3 };

/** Flags worth showing, the surest first. Ones you rejected are only counted. */
export function flagsToShow(flags: FlagRecord[]): { shown: FlagRecord[]; rejected: number } {
  const shown = flags.filter((f) => f.state !== 'rejected').sort((a, b) => ORDER[a.state] - ORDER[b.state]);
  return { shown, rejected: flags.length - shown.length };
}
