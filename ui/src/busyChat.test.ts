import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nextBusyId } from './busyChat.ts';

test('the chat in front when work starts is the busy one', () => {
  assert.equal(nextBusyId(null, true, 'c1'), 'c1');
});

test('it stays the same chat when another is opened while it works', () => {
  assert.equal(nextBusyId('c1', true, 'c2'), 'c1');
});

test('nothing is busy when nothing works, and the home screen is no chat', () => {
  assert.equal(nextBusyId('c1', false, 'c1'), null);
  assert.equal(nextBusyId(null, true, ''), null);
});
