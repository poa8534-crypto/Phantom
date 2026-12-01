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
    { type: 'tick', at: 900 },
    { type: 'vad', speaking: true, at: 1000 }, // you carry on
    { type: 'tick', at: 1200 },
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

test('you can interrupt the assistant, but a blip does not', () => {
  const speaking = run([on, { type: 'vad', speaking: true, at: 0 }, { type: 'vad', speaking: false, at: 900 }, { type: 'tick', at: 1500 }, { type: 'transcript', text: 'hi', final: true, at: 1600 }, { type: 'tts-start', at: 2000 }]).state;
  assert.equal(speaking.phase, 'speaking');
  const blip = run([{ type: 'vad', speaking: true, at: 3000 }, { type: 'vad', speaking: false, at: 3050 }], speaking);
  assert.equal(blip.state.phase, 'speaking');
  assert.deepEqual(blip.actions, []);
  const barge = run([{ type: 'vad', speaking: true, at: 3000 }, { type: 'vad', speaking: true, at: 3000 + DEFAULT_CONFIG.bargeInMs }], speaking);
  assert.deepEqual(barge.actions, [{ type: 'stop-speaking' }]);
  assert.equal(barge.state.phase, 'hearing');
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
