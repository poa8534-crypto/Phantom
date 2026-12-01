// Sending a spoken question: waiting for the turn to be free, and where its answer will appear.
// Pure, so it can be tested without React or the desktop app.

export type TurnWait = 'go' | 'stale' | 'busy';

/**
 * Wait until the previous turn (usually the reply you just cut off) has finished. 'stale' as soon as a newer
 * question or an interruption has taken over, so an old question is never sent late; 'busy' if the turn is still
 * taken after `limitMs`.
 */
export async function waitForTurn(
  busy: () => boolean,
  isCurrent: () => boolean,
  opts: { limitMs?: number; stepMs?: number; sleep?: (ms: number) => Promise<void>; now?: () => number } = {},
): Promise<TurnWait> {
  const { limitMs = 120_000, stepMs = 100 } = opts;
  const sleep = opts.sleep ?? ((ms: number) => new Promise<void>((r) => setTimeout(r, ms)));
  const now = opts.now ?? Date.now;
  const until = now() + limitMs;
  while (busy()) {
    if (!isCurrent()) return 'stale';
    if (now() >= until) return 'busy';
    await sleep(stepMs);
  }
  return isCurrent() ? 'go' : 'stale';
}

/**
 * The last message before a question sent to `challengeId`: its answer is the first agent message after it. Only
 * the conversation on screen is known here; a question that goes to another challenge (a new one made from the home
 * screen) starts from its beginning.
 */
export function lastIdBefore(challengeId: string, onScreen: { challengeId: string; messages: { id: string }[] }): string {
  if (challengeId !== onScreen.challengeId) return '';
  return onScreen.messages[onScreen.messages.length - 1]?.id ?? '';
}
