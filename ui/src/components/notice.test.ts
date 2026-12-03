import { test } from 'node:test';
import assert from 'node:assert/strict';
import { splitNotice } from './notice.ts';

test('the closing note of a reply becomes a notice and leaves the answer whole', () => {
  const r = splitNotice('If a file shows up, tell me its name.\n\n(The suggested command is not offered: there is nothing yet to run a command against; add a file or a target first.)');
  assert.equal(r.body, 'If a file shows up, tell me its name.');
  assert.match(r.notice, /^The suggested command is not offered/);
});

test('a plain reply, or one that only has a bracket inside a sentence, is left alone', () => {
  for (const t of ['Open the page (it is in the Browser tab) and read it.', 'Run file (and exiftool).', '(only a note)', 'No note here.']) {
    assert.deepEqual(splitNotice(t), { body: t, notice: '' }, t);
  }
});

test('a note with brackets inside it is kept whole', () => {
  const r = splitNotice('Done.\n(Opened in the Browser: http://x.test/a_(b))');
  assert.equal(r.body, 'Done.');
  assert.equal(r.notice, 'Opened in the Browser: http://x.test/a_(b)');
});
