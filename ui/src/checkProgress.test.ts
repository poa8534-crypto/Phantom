import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkProgress } from './checkProgress.ts';

test('shows how far a check has got while steps are still waiting', () => {
  const r = checkProgress([{ status: 'approved' }, { status: 'pending', purpose: 'Name the software' }, { status: 'pending' }]);
  assert.deepEqual(r, { settled: 1, total: 3, next: 'Name the software', progress: 1 / 3 });
});

test('rejected steps count as settled, so nothing is stuck once the rest are decided', () => {
  assert.equal(checkProgress([{ status: 'rejected' }, { status: 'rejected' }, { status: 'approved' }]), null);
  assert.equal(checkProgress([{ status: 'rejected' }, { status: 'rejected' }, { status: 'approved' }, { status: 'approved' }]), null);
});

test('no card before anything is decided, or for a single step', () => {
  assert.equal(checkProgress([{ status: 'pending' }, { status: 'pending' }]), null);
  assert.equal(checkProgress([{ status: 'approved' }]), null);
});
