import { test } from 'node:test';
import assert from 'node:assert/strict';
import { overlaps } from './cover.ts';
import { pieces } from './links.ts';

const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });

test('only a shared area covers the browser', () => {
  const page = box(100, 100, 500, 400);
  assert.ok(overlaps(page, box(450, 50, 600, 150)));
  assert.ok(overlaps(page, box(0, 0, 900, 900)));
  assert.ok(!overlaps(page, box(500, 100, 700, 400)), 'touching edges');
  assert.ok(!overlaps(page, box(200, 200, 200, 300)), 'an element with no width');
  assert.ok(!overlaps(box(0, 0, 0, 0), box(0, 0, 10, 10)), 'a hidden panel');
});

test('addresses are found without the punctuation around them', () => {
  const links = (t: string) => pieces(t).filter((p) => p.link).map((p) => p.text);
  assert.deepEqual(links('See https://a.test/x?y=1.'), ['https://a.test/x?y=1']);
  assert.deepEqual(links('(http://a.test/p) and SRC: https://b.test/'), ['http://a.test/p', 'https://b.test/']);
  assert.deepEqual(links('https://en.wikipedia.org/wiki/X_(y)'), ['https://en.wikipedia.org/wiki/X_(y)']);
  assert.deepEqual(links('nothing here, not even file:///etc/passwd or javascript:alert(1)'), []);
  for (const t of ['a https://x.test), b', 'https://', 'plain', '']) {
    assert.equal(pieces(t).map((p) => p.text).join(''), t);
  }
});
