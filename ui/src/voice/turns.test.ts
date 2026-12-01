import { test } from 'node:test';
import assert from 'node:assert/strict';
import { initialTurn, orbFor, stageFor, step, DEFAULT_CONFIG, type TurnAction, type TurnEvent, type TurnState } from './turns.ts';

function run(events: TurnEvent[], from: TurnState = initialTurn()) {
  let state = from;
  const actions: TurnAction[] = [];
  for (const ev of events) {
    const r = step(state, ev);
    state = r.state;
    actions.push(...r.actions);
  }
  return { state, actions };
}

const on: TurnEvent = { type: 'voice-on' };

test('a normal turn, with its latencies', () => {
  const { state, actions } = run([
    on,
    { type: 'vad', speaking: true, at: 1000 },
    { type: 'vad', speaking: true, at: 1800 },
    { type: 'vad', speaking: false, at: 2000 },
    { type: 'tick', at: 2300 }, // 300 ms of silence: not yet
    { type: 'tick', at: 2500 }, // 500 ms: done
    { type: 'transcript', text: 'where do I start', final: true, at: 2900 },
    { type: 'llm-first-token', at: 3400 },
    { type: 'tts-start', at: 3900 },
  ]);
  assert.deepEqual(actions, [{ type: 'stop-recording' }, { type: 'ask', text: 'where do I start' }]);
  assert.equal(state.phase, 'speaking');
  assert.deepEqual(state.metrics, { sttMs: 900, llmFirstTokenMs: 500, ttsFirstAudioMs: 500, totalMs: 1900 });
});

test('waits for the end of the silence: a pause inside a sentence is not the end', () => {
  const { state, actions } = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 600 },
    { type: 'tick', at: 800 }, // 200 ms of silence: not yet
    { type: 'vad', speaking: true, at: 850 }, // you carry on
    { type: 'tick', at: 1100 },
  ]);
  assert.deepEqual(actions, []);
  assert.equal(state.phase, 'hearing');
});

test('a click or cough is thrown away', () => {
  const { state, actions } = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 100 },
    { type: 'tick', at: 700 },
  ]);
  assert.deepEqual(actions, [{ type: 'discard-recording' }]);
  assert.equal(state.phase, 'idle');
});

test('an empty transcript ends the turn without asking the model', () => {
  const { state, actions } = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 800 },
    { type: 'tick', at: 1400 },
    { type: 'transcript', text: '   ', final: true, at: 1800 },
  ]);
  assert.deepEqual(actions, [{ type: 'stop-recording' }]);
  assert.equal(state.phase, 'idle');
});

test('when the worker reports an interruption, it goes straight to listening', () => {
  const speaking = run([on, { type: 'vad', speaking: true, at: 0 }, { type: 'vad', speaking: false, at: 900 }, { type: 'tick', at: 1300 }, { type: 'transcript', text: 'hi', final: true, at: 1600 }, { type: 'tts-start', at: 2000 }]).state;
  assert.equal(speaking.phase, 'speaking');
  // Speech starting while it talks is the worker's business: nothing happens here until it says so.
  const during = run([{ type: 'vad', speaking: true, at: 3000 }, { type: 'tick', at: 3600 }], speaking);
  assert.equal(during.state.phase, 'speaking');
  assert.deepEqual(during.actions, []);
  const cut = run([{ type: 'interrupted', at: 3250 }], speaking);
  assert.equal(cut.state.phase, 'hearing');
  assert.equal(cut.state.questionPending, false);
  // Your words then flow as any turn does.
  const turn = run([{ type: 'vad', speaking: false, at: 5000 }, { type: 'tick', at: 5400 }], cut.state);
  assert.deepEqual(turn.actions, [{ type: 'stop-recording' }]);
});

test('an interruption while it is still thinking also goes to listening', () => {
  const thinking = run([on, { type: 'vad', speaking: true, at: 0 }, { type: 'vad', speaking: false, at: 900 }, { type: 'tick', at: 1300 }, { type: 'transcript', text: 'hi', final: true, at: 1600 }]).state;
  assert.equal(thinking.phase, 'thinking');
  assert.equal(run([{ type: 'interrupted', at: 2000 }], thinking).state.phase, 'hearing');
});

test('running tools move the orb to the side, and back when they finish', () => {
  let r = run([on, { type: 'task-start' }]);
  assert.equal(r.state.phase, 'working');
  assert.equal(stageFor(r.state), 'dock');
  r = run([{ type: 'task-start' }, { type: 'task-end', at: 10 }], r.state);
  assert.equal(r.state.phase, 'working', 'one task is still running');
  r = run([{ type: 'task-end', at: 20 }], r.state);
  assert.equal(r.state.tasks, 0);
  assert.equal(stageFor(r.state), 'takeover');
});

test('talking takes the whole screen, the orb looks right for each phase', () => {
  const talking = run([on, { type: 'vad', speaking: true, at: 0 }]).state;
  assert.equal(stageFor(talking), 'takeover');
  assert.equal(orbFor(talking.phase), 'listening');
  assert.equal(orbFor('thinking'), 'thinking');
  assert.equal(orbFor('speaking'), 'speaking');
  assert.equal(orbFor('idle'), 'idle');
  assert.equal(stageFor(initialTurn()), 'hidden');
});

test('a stuck microphone is cut off', () => {
  const { actions, state } = run([on, { type: 'vad', speaking: true, at: 0 }, { type: 'vad', speaking: true, at: 29_000 }, { type: 'tick', at: DEFAULT_CONFIG.maxUtteranceMs }]);
  assert.deepEqual(actions, [{ type: 'stop-recording' }]);
  assert.equal(state.phase, 'transcribing');
});

test('events are ignored while voice is off, and ending voice resets everything', () => {
  assert.equal(run([{ type: 'vad', speaking: true, at: 0 }]).state.phase, 'idle');
  const r = run([on, { type: 'vad', speaking: true, at: 0 }, { type: 'voice-off' }]);
  assert.equal(r.state.voiceOn, false);
  assert.equal(r.state.phase, 'idle');
});

test('a reply with nothing to say aloud ends the turn quietly', () => {
  const { state } = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 900 },
    { type: 'tick', at: 1500 },
    { type: 'transcript', text: 'run it', final: true, at: 1800 },
    { type: 'llm-first-token', at: 2000 },
    { type: 'no-speech' },
  ]);
  assert.equal(state.phase, 'idle');
});

test('a command approved by hand does not leave voice stuck on thinking', () => {
  // No question was asked: a task starts and ends while voice is on.
  const r = run([on, { type: 'task-start' }, { type: 'task-end', at: 5000 }]);
  assert.equal(r.state.phase, 'idle');
  assert.equal(r.state.questionPending, false);
  // And you can still talk afterwards.
  const after = run([{ type: 'vad', speaking: true, at: 6000 }], r.state);
  assert.equal(after.state.phase, 'hearing');
});

test('a question that is out still waits for its answer after a task ends', () => {
  const r = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 900 },
    { type: 'tick', at: 1300 },
    { type: 'transcript', text: 'run it', final: true, at: 1500 },
    { type: 'task-start' },
    { type: 'task-end', at: 4000 },
  ]);
  assert.equal(r.state.phase, 'thinking');
  assert.equal(r.state.questionPending, true);
});

test('the watchdog ends a wait that never finishes', () => {
  const waiting = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 900 },
    { type: 'tick', at: 1300 },
    { type: 'transcript', text: 'where do I start', final: true, at: 1500 },
  ]).state;
  assert.equal(waiting.phase, 'thinking');
  const early = run([{ type: 'tick', at: 1500 + DEFAULT_CONFIG.maxWaitMs - 1 }], waiting);
  assert.equal(early.state.phase, 'thinking');
  const late = run([{ type: 'tick', at: 1500 + DEFAULT_CONFIG.maxWaitMs }], waiting);
  assert.deepEqual(late.actions, [{ type: 'gave-up' }]);
  assert.equal(late.state.phase, 'idle');
  // Voice listens again.
  assert.equal(run([{ type: 'vad', speaking: true, at: 200_000 }], late.state).state.phase, 'hearing');
});

test('the wake phrase starts a session that ends by itself, and speech keeps it going', () => {
  const woke = run([{ type: 'wake', at: 1000 }]).state;
  assert.equal(woke.voiceOn, true);
  assert.equal(woke.autoEnd, true);
  assert.equal(woke.phase, 'idle');
  // Nobody speaks: after the follow-up window the session ends and the interface goes back to waiting.
  const early = run([{ type: 'tick', at: 1000 + DEFAULT_CONFIG.followUpMs - 1 }], woke);
  assert.deepEqual(early.actions, []);
  const late = run([{ type: 'tick', at: 1000 + DEFAULT_CONFIG.followUpMs }], woke);
  assert.deepEqual(late.actions, [{ type: 'end-session' }]);
  assert.equal(late.state.voiceOn, false);
  // Speaking resets the clock.
  const spoke = run([{ type: 'tick', at: 5000 }, { type: 'vad', speaking: true, at: 6000 }, { type: 'tick', at: 6100 }], woke);
  assert.equal(spoke.state.phase, 'hearing');
  assert.deepEqual(spoke.actions, []);
  assert.equal(spoke.state.idleSince, undefined);
});

test('a session started by hand never ends by itself', () => {
  const r = run([on, { type: 'tick', at: 0 }, { type: 'tick', at: 600_000 }]);
  assert.deepEqual(r.actions, []);
  assert.equal(r.state.voiceOn, true);
});

test('the follow-up clock restarts after each answer', () => {
  const speaking = run([
    { type: 'wake', at: 0 },
    { type: 'vad', speaking: true, at: 1000 },
    { type: 'vad', speaking: false, at: 2000 },
    { type: 'tick', at: 2400 },
    { type: 'transcript', text: 'hi', final: true, at: 2600 },
    { type: 'tts-start', at: 3000 },
    { type: 'tts-end', at: 5000 },
    { type: 'tick', at: 5050 }, // idle again: the clock starts here
  ]);
  assert.equal(speaking.state.phase, 'idle');
  assert.deepEqual(run([{ type: 'tick', at: 5050 + DEFAULT_CONFIG.followUpMs - 1 }], speaking.state).actions, []);
  assert.deepEqual(run([{ type: 'tick', at: 5050 + DEFAULT_CONFIG.followUpMs }], speaking.state).actions, [{ type: 'end-session' }]);
});

test('an acknowledgement that ends before the answer returns to waiting, not to idle', () => {
  const speaking = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 900 },
    { type: 'tick', at: 1300 },
    { type: 'transcript', text: 'hi', final: true, at: 1600 },
    { type: 'tts-start', at: 2300 }, // "let me see"
  ]).state;
  assert.equal(speaking.phase, 'speaking');
  const waiting = run([{ type: 'filler-end', at: 3000 }], speaking).state;
  assert.equal(waiting.phase, 'thinking');
  assert.equal(waiting.questionPending, true);
  // The wake-up session must not time out while the answer is still being worked out.
  assert.deepEqual(run([{ type: 'tick', at: 3000 + 20_000 }], waiting).actions.filter((a) => a.type === 'end-session'), []);
});

test('a sentence that was already on its way does not overwrite your turn when you have started talking', () => {
  const speaking = run([
    on,
    { type: 'vad', speaking: true, at: 0 },
    { type: 'vad', speaking: false, at: 900 },
    { type: 'tick', at: 1300 },
    { type: 'transcript', text: 'hi', final: true, at: 1600 },
    { type: 'tts-start', at: 2300 },
  ]).state;
  const hearing = run([{ type: 'interrupted', at: 2800 }], speaking).state;
  assert.equal(hearing.phase, 'hearing');
  const after = run([{ type: 'tts-start', at: 200 }], hearing).state;
  assert.equal(after.phase, 'hearing');
});
