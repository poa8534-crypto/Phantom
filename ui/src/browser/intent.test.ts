import test from 'node:test';
import assert from 'node:assert/strict';
import { openIntent } from './intent.ts';

const target = 'https://exorvio.com/learn?exercise=ctf-intro-rules';

test('opening a link or the site is understood', () => {
  assert.equal(openIntent('open this link in the in-broswer tool', target), target);
  assert.equal(openIntent('please open https://example.com/a?b=1.', target), 'https://example.com/a?b=1');
  assert.equal(openIntent('go to www.example.com', ''), 'http://www.example.com');
  assert.equal(openIntent('open the website in the browser', target), target);
});

test('other requests are left to the model', () => {
  assert.equal(openIntent('open the file in a hex editor', target), null);
  assert.equal(openIntent('how do I open a link in Burp?', target), null);
  assert.equal(openIntent('open the site in the browser', ''), null);
  assert.equal(openIntent('what is XOR', target), null);
});
