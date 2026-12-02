import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hostFirewallLabel } from './hostfw.ts';

test('host firewall label', () => {
  assert.equal(hostFirewallLabel({ state: 'active', persistent: true, detail: '' }), 'active (persistent)');
  assert.equal(hostFirewallLabel({ state: 'active', persistent: false, detail: '' }), 'active');
  assert.equal(hostFirewallLabel({ state: 'active', detail: '' }), 'active');
  assert.equal(hostFirewallLabel({ state: 'unknown', persistent: true, detail: '' }), 'unknown');
});
