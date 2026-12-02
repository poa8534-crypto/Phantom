// The guard's alerts as the backend sends them, and which buttons each one gets.
// Pure functions only, so they can be tested with `node --test`.

export interface GuardAlert {
  id: number;
  rule: string;
  title: string;
  intrusion: boolean;
  at: number;
  facts: string[];
  display: string[];
  responses: string[];
}

export interface ArtexState {
  running: boolean;
  portOpen: boolean;
  url: string;
}

export interface GuardStatus {
  alerts: GuardAlert[];
  baselineAt: number | null;
  artex: ArtexState;
}

export type GuardAction = 'dismiss' | 'accept-changes' | 'fix-permissions';

/** Buttons for one alert. Each one is a click; nothing here runs by itself. */
export function actionsFor(alert: GuardAlert): GuardAction[] {
  const out: GuardAction[] = [];
  if (alert.rule === 'tool-definition-changed' || alert.rule === 'helper-script-changed') out.push('accept-changes');
  if (alert.rule === 'folder-permissions') out.push('fix-permissions');
  out.push('dismiss');
  return out;
}

export const ACTION_LABEL: Record<GuardAction, string> = {
  dismiss: 'Dismiss',
  'accept-changes': 'These changes are mine',
  'fix-permissions': 'Set folders to 0700',
};

/** Newest first; intrusions before notices. */
export function sortAlerts(alerts: GuardAlert[]): GuardAlert[] {
  return [...alerts].sort((a, b) => Number(b.intrusion) - Number(a.intrusion) || b.at - a.at);
}

export function timeOf(ms: number): string {
  const d = new Date(ms);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleString();
}
