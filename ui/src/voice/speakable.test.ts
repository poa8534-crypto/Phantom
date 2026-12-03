import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sentences, SPEAK_LIMIT, speakable , isWebSearch, webQuestion } from './speakable.ts';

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

test('a bare tool name is spoken, anything that looks like a command is not', () => {
  assert.match(speakable('Try `strings` first.'), /Try strings first\./);
  for (const code of ['cat flag.txt', 'nc 10.0.0.1 1337', '/etc/passwd', 'rm -rf x', 'a;b', 'ls|wc']) {
    const out = speakable(`Run \`${code}\` now.`);
    for (const bad of ['cat ', 'nc ', '10.0', 'passwd', 'rm ', 'a;b', 'ls|']) assert.ok(!out.includes(bad), `${code} leaked: ${out}`);
  }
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

test('addresses, short paths and tilde-fenced code are not read out', () => {
  const out = speakable('The host 192.168.1.20:8080 serves /etc/passwd and ~/notes.txt.\n~~~\nsecret dump\n~~~');
  for (const bad of ['192.168', '8080', 'passwd', 'notes.txt', 'secret dump']) assert.ok(!out.includes(bad), `${bad} leaked: ${out}`);
  assert.match(out, /an address/);
});

test('web search phrases, and sources are never spoken', () => {
  // Only explicit web phrases search the web.
  for (const said of [
    'search the web for the latest rust version',
    'Search the web, for the latest rust version.',
    'search online for CVE 2024 3094',
    'Search the internet for the newest Kali release',
    'look up online the default tomcat password',
    'Google: CVE 2024 3094',
    'can you google the latest rust version',
    'web search rust release notes',
  ]) assert.equal(isWebSearch(said), true, said);
  // Everyday phrasing about the challenge stays with the chosen model.
  for (const said of [
    'find out what this binary does',
    'search for the flag in the pcap',
    'look up the strings in the file',
    'Look up CVE 2024 3094',
    'what does this file contain',
    'search',
    'search the web',
    "Google's DNS is at which address?",
  ]) assert.equal(isWebSearch(said), false, said);
  assert.equal(webQuestion('search the web for rust version'), 'rust version');
  assert.equal(webQuestion('Google: rust version'), 'rust version');
  const said = speakable('Rust is at 1.100. Should I proceed?\nSRC: https://blog.rust-lang.org/x');
  assert.ok(!said.includes('SRC') && !said.includes('link') && said.startsWith('Rust is at 1.100. Should I proceed?'), said);
});

test('an address to show in the Browser is neither read out nor called code', () => {
  const text = speakable('Opening it.\n```open\nhttps://example.com/a\n```\nHave a look.');
  assert.ok(!text.includes('example.com') && !text.includes('more on screen'), text);
});

test('a refused suggestion is not read out and never claims a card is on screen', () => {
  const reply = 'Try this.\n\n```text\nls -la\n```\n\n(The suggested command is not offered: there is nothing yet to run a command against; add a file or a target first.)';
  const said = speakable(reply);
  assert.doesNotMatch(said, /not offered|approve|I suggest a command/);
});
