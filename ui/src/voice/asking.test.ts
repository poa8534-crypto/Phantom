import { test } from 'node:test';
import assert from 'node:assert/strict';
import { lastIdBefore, waitForTurn } from './asking.ts';

const instant = { sleep: async () => {}, stepMs: 100 };

test('a question waits for the cancelled turn to finish, however long it takes, then goes', async () => {
  let checks = 0;
  const busy = () => ++checks < 80; // 8 s of a reply finishing: longer than the old fixed 4 s
  assert.equal(await waitForTurn(busy, () => true, instant), 'go');
  assert.equal(checks, 80);
});

test('a question that a newer one replaced while it waited is never sent', async () => {
  let current = true;
  let checks = 0;
  const busy = () => {
    if (++checks === 5) current = false; // you cut in, or asked something else
    return true;
  };
  assert.equal(await waitForTurn(busy, () => current, instant), 'stale');
  // Replaced at the very moment the turn became free: still not sent.
  assert.equal(await waitForTurn(() => false, () => false, instant), 'stale');
});

test('a turn that never frees up ends the wait', async () => {
  let t = 0;
  const r = await waitForTurn(() => true, () => true, { ...instant, limitMs: 1_000, now: () => (t += 100) });
  assert.equal(r, 'busy');
});

test('a question from the home screen goes to a new challenge: its answer is that conversation\'s first reply', () => {
  const onScreen = { challengeId: '7', messages: [{ id: '40' }, { id: '41' }] };
  assert.equal(lastIdBefore('7', onScreen), '41');
  assert.equal(lastIdBefore('9', onScreen), ''); // the new challenge, not the one that was open
  assert.equal(lastIdBefore('7', { challengeId: '7', messages: [] }), '');
});
