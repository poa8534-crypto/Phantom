import { test } from 'node:test';
import assert from 'node:assert/strict';
import { moodOf, SPEED, TINT, ACKNOWLEDGEMENTS } from './mood.ts';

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
