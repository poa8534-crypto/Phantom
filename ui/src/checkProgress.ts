/** How far a multi-step check is: a step is settled once it is approved (and run) or rejected. The card shows only
 *  while steps are still waiting, so rejecting the rest can never leave it stuck. */
export interface StepLike {
  status: string;
  purpose?: string;
}

export function checkProgress(steps: StepLike[]): { settled: number; total: number; next?: string; progress: number } | null {
  const pending = steps.filter((e) => e.status === 'pending');
  const settled = steps.filter((e) => e.status !== 'pending').length;
  if (steps.length < 2 || settled === 0 || pending.length === 0) return null;
  return { settled, total: steps.length, next: pending[0].purpose, progress: settled / steps.length };
}
