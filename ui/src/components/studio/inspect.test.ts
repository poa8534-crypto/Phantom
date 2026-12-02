import { test } from 'node:test';
import assert from 'node:assert/strict';
import { absolute, samePage } from './inspect.ts';

test('links on a page become web addresses, and nothing else', () => {
  assert.equal(absolute('/admin', 'http://t.test/a/b'), 'http://t.test/admin');
  assert.equal(absolute('c', 'http://t.test/a/b'), 'http://t.test/a/c');
  assert.equal(absolute('https://x.test/', 'http://t.test/'), 'https://x.test/');
  assert.equal(absolute('javascript:alert(1)', 'http://t.test/'), null);
  assert.equal(absolute('file:///etc/passwd', 'http://t.test/'), null);
  assert.equal(absolute('/a', 'not a page'), null);
});

test('the same page, whatever the fragment or a missing slash on the root', () => {
  assert.ok(samePage('http://t.test', 'http://t.test/#top'));
  assert.ok(!samePage('http://t.test/a', 'http://t.test/b'));
  assert.ok(!samePage('http://t.test/?q=1', 'http://t.test/?q=2'));
});
