import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sentences, SPEAK_LIMIT, speakable } from './speakable.ts';

test('plain prose is spoken as it is', () => {
  assert.equal(speakable('The file is a PNG. Check for hidden data.'), 'The file is a PNG. Check for hidden data.');
});

test('a suggested command is not read out, it is pointed to', () => {
  const out = speakable('Look inside it.\n\n```run\nbinwalk -e evidence.png\n```\nThen tell me what you see.');
  assert.ok(!out.includes('binwalk -e'), out);
  assert.match(out, /Look inside it/);
  assert.match(out, /command/);
  assert.match(out, /approve/);
});

test('code blocks, hex, base64, urls, paths and flags never reach the voice', () => {
  const out = speakable(
    'Found `flag{demo_value}` and 5f4dcc3b5aa765d61d8327deb882cf99 in /home/user/.local/share/ctfdeck/work/1/out.bin, see https://example.org/a/b?c=d for QmFzZTY0U3RyaW5nVGhhdElzTG9uZ0Vub3VnaA==\n```\nxxd dump 00000000: 4d5a\n```',
  );
  for (const bad of ['flag{', '5f4dcc', '/home/user', 'https://', 'QmFzZTY0', '00000000', 'xxd']) assert.ok(!out.includes(bad), `${bad} leaked: ${out}`);
});

test('short inline names are kept, long inline code is not', () => {
  assert.match(speakable('Try `strings` first.'), /Try strings first\./);
  const out = speakable('Run `strings -n 8 /home/user/some/long/path/file.bin | grep flag` now.');
  assert.ok(!out.includes('grep'), out);
  assert.match(out, /on screen/);
});

test('markdown furniture is removed', () => {
  const out = speakable('## Plan\n- **First**, check the header\n- Then the [docs](https://x.y/z)\n1. Done');
  assert.ok(!/[#*\[\]()]/.test(out), out);
  assert.match(out, /First/);
  assert.match(out, /docs/);
});

test('long replies are cut at a sentence and say the rest is on screen', () => {
  const long = Array.from({ length: 80 }, (_, i) => `Sentence number ${i} is here.`).join(' ');
  const out = speakable(long);
  assert.ok(out.length <= SPEAK_LIMIT + 40, String(out.length));
  assert.match(out, /rest is on screen\.$/);
});

test('empty and code-only replies do not crash', () => {
  assert.equal(speakable(''), '');
  assert.equal(speakable('   \n\n '), '');
  assert.match(speakable('```\nonly code\n```'), /more on screen/);
  assert.doesNotThrow(() => speakable('```run\nunclosed'));
});

test('sentences split for streaming speech', () => {
  assert.deepEqual(sentences('One. Two? Three! Four'), ['One.', 'Two?', 'Three!', 'Four']);
  assert.deepEqual(sentences(''), []);
});
