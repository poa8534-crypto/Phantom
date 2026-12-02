import test from 'node:test';
import assert from 'node:assert/strict';
import { greetingFor } from './greeting.ts';

test('the first launch of a day greets in full, later ones welcome back', () => {
  const morning = new Date(2026, 11, 2, 8, 0);
  const first = greetingFor(morning, null);
  assert.match(first.text, /^Good morning/);
  assert.match(greetingFor(new Date(2026, 11, 2, 20, 0), first.day).text, /^Welcome back/);
  assert.match(greetingFor(new Date(2026, 11, 3, 20, 0), first.day).text, /^Good evening/);
});
