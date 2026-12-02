import { test } from 'node:test';
import assert from 'node:assert/strict';
import { actionsFor, sortAlerts, type GuardAlert } from './guard.ts';

const alert = (rule: string, extra: Partial<GuardAlert> = {}): GuardAlert => ({
  id: 1, rule, title: rule, intrusion: rule !== 'folder-permissions', at: 0, facts: [], display: [], responses: [], ...extra,
});

test('tamper alerts can be accepted, permission notices fixed, everything dismissed', () => {
  assert.deepEqual(actionsFor(alert('tool-definition-changed')), ['accept-changes', 'dismiss']);
  assert.deepEqual(actionsFor(alert('helper-script-changed')), ['accept-changes', 'dismiss']);
  assert.deepEqual(actionsFor(alert('folder-permissions')), ['fix-permissions', 'dismiss']);
  assert.deepEqual(actionsFor(alert('exposed-listener')), ['dismiss']);
});

test('intrusions come first, newest first', () => {
  const sorted = sortAlerts([
    alert('folder-permissions', { id: 1, at: 30 }),
    alert('exposed-listener', { id: 2, at: 10 }),
    alert('failed-unlocks', { id: 3, at: 20 }),
  ]);
  assert.deepEqual(sorted.map((a) => a.id), [3, 2, 1]);
});
