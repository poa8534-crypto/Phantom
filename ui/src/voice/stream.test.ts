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

// Cases found in review: a boundary that moves when the next piece arrives, and a command split across pieces.
test('a decimal split across pieces is not a sentence end, and nothing is lost', () => {
  const { all } = feed(['Version 2.', '5 is vulnerable. Upgrade it.']);
  assert.deepEqual(all, ['Version 2.5 is vulnerable.', 'Upgrade it.']);
});

test('inline code split across pieces is never spoken', () => {
  const { all } = feed(['Run `cat flag.', 'txt` to see it. Then stop.']);
  for (const spoken of all) assert.ok(!/flag\.|txt|cat flag/.test(spoken), spoken);
  assert.ok(all.includes('Then stop.'));
});

test('an address split across pieces is said as an address, never as a fragment', () => {
  const { all } = feed(['Send it to 10.0.0.', '1 now. Done.']);
  assert.deepEqual(all, ['Send it to an address now.', 'Done.']);
});

test('indented code that was never fenced is not spoken', () => {
  const { all } = feed(['Try this:\n\n    nmap -sV 10.0.0.5\n\nThen read it.']);
  for (const spoken of all) assert.ok(!/nmap|sV/.test(spoken), spoken);
  assert.ok(all.includes('Then read it.'));
  assert.ok(all.includes('There is more on screen.'));
});

test('every way of cutting the pieces gives the same sentences as the whole reply', () => {
  const reply = 'First, look at the header. It says version 2.5 of the server!\n\nIs it patched? Run `strings` next.\n\n```run\nstrings -n 8 file.bin\n```\nThen read the top of the output.';
  const whole = sentences(speakable(reply));
  for (const size of [1, 2, 3, 5, 7, 11, 40]) {
    const { all } = feed(reply.match(new RegExp(`[\\s\\S]{1,${size}}`, 'g'))!);
    assert.deepEqual(all, whole, `pieces of ${size}`);
  }
});

test('a very long reply stops at the cap and says the rest is on screen', () => {
  const long = Array.from({ length: 80 }, (_, i) => `This is sentence number ${i} of a very long answer.`).join(' ');
  const { all } = feed([long]);
  assert.ok(all.join(' ').length < 800);
  assert.equal(all[all.length - 1], 'The rest is on screen.');
});

test('the stored text finishes what the pieces left out', () => {
  const s = new ReplyStream();
  s.push('Hello there. How are');
  assert.deepEqual(s.finish('Hello there. How are you today?'), ['How are you today?']);
});

test('a command the app refused is not announced as waiting on screen', () => {
  const s = new ReplyStream();
  const said: string[] = [];
  for (const piece of ['Look at the page. ', '```run\nls\n```\n']) said.push(...s.push(piece));
  said.push(...s.finish('Look at the page. \n```text\nls\n```\n\n(The suggested command is not offered: there is nothing yet to run a command against.)'));
  assert.doesNotMatch(said.join(' '), /on screen for you to approve|I suggest a command/);
});
