import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dismissIntent } from './dismiss.ts';

test('commands to go away are caught', () => {
  for (const said of ['go away', 'Okay, go away.', 'I said go away', 'just go away already', 'can you go away', 'dismiss yourself', 'turn yourself off', 'that will be all', 'bye', 'see you later', 'go to sleep']) {
    assert.equal(dismissIntent(said), true, said);
  }
});

test('mentions and questions about going away are not', () => {
  for (const said of ['how do I go away from this page in the app', 'stop the music', 'what does a dismissed case mean', 'go on', 'turn off the wifi', 'why did the process go away', 'explain what leave means in bash', 'close the terminal tab', 'the server went away']) {
    assert.equal(dismissIntent(said), false, said);
  }
});

test('right after her question a short no or never mind is an answer, but go away still dismisses', () => {
  for (const said of ['never mind', 'cancel', 'not now', 'stop', 'forget it']) {
    assert.equal(dismissIntent(said, true), false, said);
    assert.equal(dismissIntent(said, false), true, said);
  }
  assert.equal(dismissIntent('no', true), false);
  for (const said of ['go away', 'dismiss yourself', 'bye', 'turn yourself off', 'that will be all']) {
    assert.equal(dismissIntent(said, true), true, said);
  }
});

test('speech-model slips still dismiss, ordinary sentences do not', () => {
  for (const said of ['That would be all.', 'That will be alls.', 'leave me alones.']) assert.equal(dismissIntent(said), true, said);
  for (const said of ['what does less do', 'show me the bus', 'this is all', 'go on']) assert.equal(dismissIntent(said), false, said);
});
