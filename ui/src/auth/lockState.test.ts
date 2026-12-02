import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  formatWait,
  isLockedError,
  lockChanged,
  lockedMessage,
  onLockChange,
  passphraseProblem,
  shouldReport,
  type AuthStatus,
} from './lockState.ts';

const status = (over: Partial<AuthStatus>): AuthStatus => ({
  state: 'locked',
  reason: 'started',
  failures: 0,
  wait_s: 0,
  idle_minutes: 15,
  recovery: 'rm …',
  ...over,
});

test('refusals because of the lock are recognised, other errors are not', () => {
  assert.equal(isLockedError('locked: Phantom is locked'), true);
  assert.equal(isLockedError(new Error('locked: Phantom is locked')), true);
  assert.equal(isLockedError('wrong passphrase'), false);
  assert.equal(isLockedError('the file is locked: busy'), false);
  assert.equal(isLockedError(undefined), false);
});

test('a new passphrase needs 8 characters and a matching confirmation', () => {
  assert.match(passphraseProblem('short', 'short')!, /at least 8/);
  assert.match(passphraseProblem('long enough', 'long enougH')!, /differ/);
  assert.equal(passphraseProblem('long enough', 'long enough'), null);
  // Characters, not bytes: eight emoji are eight characters.
  assert.equal(passphraseProblem('👻'.repeat(8), '👻'.repeat(8)), null);
});

test('waits read naturally', () => {
  assert.equal(formatWait(0), '0 s');
  assert.equal(formatWait(1.2), '2 s');
  assert.equal(formatWait(125), '2 min 5 s');
  assert.equal(formatWait(900), '15 min');
});

test('activity is reported at most every 15 s', () => {
  assert.equal(shouldReport(0, 14_999), false);
  assert.equal(shouldReport(0, 15_000), true);
});

test('the lock screen says why it locked', () => {
  assert.equal(lockedMessage(status({})), 'Phantom is locked.');
  assert.equal(lockedMessage(status({ reason: 'idle for 15 min' })), 'Locked after 15 min without input.');
  assert.equal(lockedMessage(status({ reason: 'guard: tool definitions changed' })), 'Locked: guard: tool definitions changed.');
});

test('listeners hear a lock change until they stop listening', () => {
  let heard = 0;
  const stop = onLockChange(() => heard++);
  lockChanged();
  stop();
  lockChanged();
  assert.equal(heard, 1);
});
