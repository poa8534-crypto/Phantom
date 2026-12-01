import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { moodOf, SPEED, TINT, ACKNOWLEDGEMENTS, paceIntent, nextPace } from './mood.ts';

test('plain statements are calm, questions are curious', () => {
  assert.equal(moodOf('The file is a PNG.'), 'calm');
  assert.equal(moodOf('Do you want me to extract it?'), 'curious');
});

test('good news is upbeat, warnings are careful, trouble is sorry', () => {
  assert.equal(moodOf('Great, binwalk found it!'), 'upbeat');
  assert.equal(moodOf('Be careful, that command writes files.'), 'careful');
  assert.equal(moodOf('Sorry, that did not work.'), 'sorry');
});

test('a worse feeling wins over a better one in the same sentence', () => {
  assert.equal(moodOf('Unfortunately it failed, but the next step is easy!'), 'sorry');
});

test('every mood has a pace and two colours, and the pace is never extreme', () => {
  for (const mood of Object.keys(SPEED) as (keyof typeof SPEED)[]) {
    assert.ok(SPEED[mood] >= 0.9 && SPEED[mood] <= 1.1, mood);
    assert.equal(TINT[mood].length, 2);
    assert.ok(TINT[mood].every((c) => /^#[0-9a-f]{6}$/i.test(c)), mood);
  }
});

test('the acknowledgements are short and nothing like a command', () => {
  for (const a of ACKNOWLEDGEMENTS) assert.ok(a.length < 30 && !/[`/\\$]/.test(a), a);
});

test('spoken pace requests are understood, and questions about speed are not taken for one', () => {
  assert.equal(paceIntent('talk faster'), 'faster');
  assert.equal(paceIntent('Can you speak a little quicker?'), 'faster');
  assert.equal(paceIntent('speed up'), 'faster');
  assert.equal(paceIntent('Slow down please'), 'slower');
  assert.equal(paceIntent('talk a bit slower'), 'slower');
  assert.equal(paceIntent('normal speed'), 'normal');
  assert.equal(paceIntent('what does this file contain'), null);
  assert.equal(paceIntent('why is my exploit running slower than the one on the server today'), null);
  assert.equal(nextPace(1, 'faster'), 1.15);
  assert.equal(nextPace(1.6, 'faster'), 1.6);
  assert.equal(nextPace(0.7, 'slower'), 0.7);
  assert.equal(nextPace(1.32, 'normal'), 1);
});

test('every case in the shared pace table (pace-cases.json, also used by Phantom Voice)', () => {
  const table = JSON.parse(readFileSync(new URL('./pace-cases.json', import.meta.url), 'utf8')) as { cases: [string, string | null][] };
  assert.ok(table.cases.length >= 30);
  for (const [said, expected] of table.cases) assert.equal(paceIntent(said), expected, said);
});
