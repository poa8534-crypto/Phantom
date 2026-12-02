import { test } from 'node:test';
import assert from 'node:assert/strict';
import { paneForKey, TOOLS, toolOf } from './panes.ts';

test('five tools, and every view has exactly one home', () => {
  assert.deepEqual(TOOLS.map((t) => t.label), ['Browser', 'Terminal', 'Files', 'Plan', 'Notes']);
  const views = TOOLS.flatMap((t) => t.views.map((v) => v.id));
  assert.deepEqual([...views].sort(), ['browser', 'flags', 'graphs', 'investigate', 'requests', 'shell', 'terminal']);
  assert.equal(toolOf('requests').id, 'browser');
  assert.equal(toolOf('terminal').id, 'terminal');
  assert.equal(toolOf('investigate').id, 'plan');
});

test('shortcuts', () => {
  const key = (code: string, shiftKey = false, ctrlKey = true) => paneForKey({ code, shiftKey, ctrlKey });
  assert.equal(key('KeyB', true), 'browser');
  assert.equal(key('KeyF', true), 'graphs');
  assert.equal(key('Backquote'), 'shell');
  assert.equal(key('KeyB'), null);
  assert.equal(key('Backquote', false, false), null);
});
