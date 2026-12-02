import { test } from 'node:test';
import assert from 'node:assert/strict';
import { actionsFor, sortAlerts, type GuardAlert } from './guard.ts';

// Logged, notified and shown only: no lock, nothing stopped.
const NOTICES = ['folder-permissions', 'exposed-listener'];

const alert = (rule: string, extra: Partial<GuardAlert> = {}): GuardAlert => ({
  id: 1, rule, title: rule, intrusion: !NOTICES.includes(rule), at: 0, facts: [], display: [], responses: [], ...extra,
});

test('tamper alerts can be accepted, permission notices fixed, everything dismissed', () => {
  assert.deepEqual(actionsFor(alert('tool-definition-changed')), ['accept-changes', 'dismiss']);
  assert.deepEqual(actionsFor(alert('helper-script-changed')), ['accept-changes', 'dismiss']);
  assert.deepEqual(actionsFor(alert('folder-permissions')), ['fix-permissions', 'dismiss']);
  assert.deepEqual(actionsFor(alert('exposed-listener')), ['dismiss']);
});

test('intrusions come first, newest first; a listener is a notice', () => {
  const sorted = sortAlerts([
    alert('folder-permissions', { id: 1, at: 30 }),
    alert('exposed-listener', { id: 2, at: 40 }),
    alert('failed-unlocks', { id: 3, at: 20 }),
    alert('tool-definition-changed', { id: 4, at: 10 }),
  ]);
  assert.deepEqual(sorted.map((a) => a.id), [3, 4, 2, 1]);
});
