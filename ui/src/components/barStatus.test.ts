import { test } from 'node:test';
import assert from 'node:assert/strict';
import { activityLabel, flagsToShow, lastLine, waitingFor } from './barStatus.ts';

const idle = { thinking: false, running: false, runningTool: false, approving: false, fetching: false };

test('says what is happening, most important first', () => {
  assert.equal(activityLabel(idle), null);
  assert.equal(activityLabel({ ...idle, thinking: true }), 'The model is replying');
  assert.equal(activityLabel({ ...idle, running: true }), 'Working');
  assert.equal(activityLabel({ ...idle, running: true, runningTool: true, thinking: true }), 'Running a command');
  assert.equal(activityLabel({ ...idle, approving: true }), 'Running a command');
  assert.equal(activityLabel({ ...idle, fetching: true }), 'Fetching a page');
});

test('only pending commands wait, and none twice', () => {
  const approval = (id: string, status: string) => ({ approval: { id, status, commandPreview: `cmd ${id}` } });
  const challenge = {
    messages: [approval('1', 'pending'), approval('2', 'approved'), {}],
    experiments: [
      { id: '1', status: 'pending', command: 'cmd 1' },
      { id: '3', status: 'pending', command: 'cmd 3' },
      { id: '4', status: 'rejected', command: 'cmd 4' },
    ],
  } as never;
  assert.deepEqual(waitingFor(challenge), [
    { id: '1', command: 'cmd 1', where: 'chat' },
    { id: '3', command: 'cmd 3', where: 'plan' },
  ]);
  assert.equal(lastLine('a\nb\n\n'), 'b');
  assert.equal(lastLine(''), '');
});

test('surest flags first, rejected only counted', () => {
  const flag = (value: string, state: string) => ({ value, state });
  const { shown, rejected } = flagsToShow([flag('a', 'candidate'), flag('b', 'rejected'), flag('c', 'verified'), flag('d', 'submitted')] as never);
  assert.deepEqual(shown.map((f) => f.value), ['d', 'c', 'a']);
  assert.equal(rejected, 1);
  assert.deepEqual(flagsToShow([]), { shown: [], rejected: 0 });
});
