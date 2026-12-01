import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ReplyStream } from './stream.ts';
import { sentences, speakable } from './speakable.ts';

function feed(pieces: string[]): { during: string[][]; all: string[] } {
  const s = new ReplyStream();
  const during = pieces.map((p) => s.push(p));
  return { during, all: [...during.flat(), ...s.finish()] };
}

test('a sentence is handed out as soon as it is complete, once', () => {
  const { during, all } = feed(['The file is', ' a PNG. Run ', 'binwalk on it. Then', ' read the output.']);
  assert.deepEqual(during[0], []);
  assert.deepEqual(during[1], ['The file is a PNG.']);
  assert.deepEqual(during[2], ['Run binwalk on it.']);
  assert.deepEqual(all, ['The file is a PNG.', 'Run binwalk on it.', 'Then read the output.']);
});

test('streamed in tiny pieces, it says exactly what the finished reply would say', () => {
  const reply = 'Look inside the image first. Run `binwalk` and check the list.\n\n```run\nbinwalk -e /home/user/evidence.png\n```\nThen tell me what it found.';
  const { all } = feed(reply.match(/.{1,3}/gs)!);
  assert.deepEqual(all, sentences(speakable(reply)));
});

test('a command split across pieces is never spoken, and is pointed to at the end', () => {
  const { during, all } = feed(['Try this. ', '```r', 'un\nbinwalk -e', ' secret.png\n``', '`\nAfter that, look.']);
  for (const spoken of all) {
    assert.ok(!/binwalk -e|secret\.png/.test(spoken), spoken);
  }
  // Nothing from inside the open block was handed out while it was open.
  assert.ok(during.slice(1, 4).every((d) => d.length === 0 || d.every((x) => !x.includes('binwalk -e'))));
  assert.match(all.join(' '), /It is on screen for you to approve/);
  assert.equal(all[0], 'Try this.');
});

test('the pointer to the screen comes last, after the prose that follows a command', () => {
  const { all } = feed(['Run it.\n```run\nls\n```\n', 'Then read the output.']);
  assert.deepEqual(all.slice(0, 2), ['Run it.', 'Then read the output.']);
  assert.match(all[all.length - 1], /approve/);
});

test('an empty or code-only reply says nothing, and does not crash', () => {
  assert.deepEqual(new ReplyStream().finish(), []);
  assert.deepEqual(feed(['```\nonly code\n```']).all.filter((x) => /only code/.test(x)), []);
});

test('a reply that never ends a sentence is still spoken when it finishes', () => {
  assert.deepEqual(feed(['Just a short answer']).all, ['Just a short answer']);
});
