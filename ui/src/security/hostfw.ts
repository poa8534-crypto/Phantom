// The Status window's host firewall line. Pure, so it can be tested with `node --test`.

export interface HostFirewall {
  state: 'active' | 'unknown';
  persistent?: boolean;
  detail: string;
}

/** "active (persistent)": Phantom's boot unit is enabled and loaded; "active": loaded until reboot. */
export function hostFirewallLabel(fw: HostFirewall): string {
  if (fw.state !== 'active') return 'unknown';
  return fw.persistent ? 'active (persistent)' : 'active';
}
