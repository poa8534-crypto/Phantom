import { ChevronDown, Laptop, Server, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, type RemoteState } from '../api';
import { useDismiss } from '../useDismiss';

const field =
  'w-full h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-white/10 text-xs text-slate-900 dark:text-slate-100';
const row =
  'w-full text-left px-2.5 py-2 rounded-lg hover:bg-slate-100 dark:hover:bg-emerald-950/60 flex items-center gap-2';

/** Choose which machine does the work, or let another machine connect to this one. */
export function ConnectionMenu({ onChanged }: { onChanged: (state: RemoteState) => void }) {
  const [state, setState] = useState<RemoteState | null>(null);
  const [open, setOpen] = useState(false);
  const [peers, setPeers] = useState<{ name: string; address: string }[]>([]);
  const [address, setAddress] = useState('');
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const [working, setWorking] = useState(false);
  const menu = useDismiss<HTMLDivElement>(open, () => setOpen(false));

  const update = (next: RemoteState) => {
    setState(next);
    onChanged(next);
  };
  const run = async (action: Promise<RemoteState>) => {
    setError('');
    setWorking(true);
    try {
      update(await action);
    } catch (e) {
      setError(String(e));
    }
    setWorking(false);
  };

  useEffect(() => {
    api.remoteState().then(update).catch(() => {});
  }, []);
  useEffect(() => {
    if (!open) return;
    setError('');
    api.peers().then(setPeers).catch((e) => setError(String(e)));
  }, [open]);

  const current = state?.hosts.find((h) => h.address === state.current);

  return (
    <div ref={menu} className="relative shrink-0">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        title="Which computer does the work"
        className={`h-7 px-2 rounded-lg border text-[11px] font-mono flex items-center gap-1.5 whitespace-nowrap ${
          current
            ? 'border-amber-500/60 text-amber-700 dark:text-amber-300'
            : 'border-emerald-500/40 text-emerald-800 dark:text-emerald-300'
        }`}
      >
        {current ? <Server className="w-3 h-3" /> : <Laptop className="w-3 h-3" />}
        <span className="max-w-[90px] truncate">{current ? current.name : 'Here'}</span>
        {state?.sharing && <span title="Other machines can connect" className="w-1.5 h-1.5 rounded-full bg-amber-500" />}
        <ChevronDown className="w-3 h-3 opacity-75" />
      </button>

      {open && state && (
        <div data-covers className="absolute right-0 mt-2 w-72 smoked-glass-heavy rounded-xl border border-slate-200 dark:border-white/10 p-2 z-50 text-xs text-slate-800 dark:text-slate-200 space-y-1">
          <button type="button" className={row} onClick={() => run(api.useHost(null))}>
            <Laptop className="w-3.5 h-3.5" /> This computer
            {!state.current && <span className="ml-auto text-emerald-500">in use</span>}
          </button>
          {state.hosts.map((h) => (
            <div key={h.address} className="flex items-center gap-1">
              <button type="button" className={row} onClick={() => run(api.useHost(h.address))}>
                <Server className="w-3.5 h-3.5" /> {h.name}
                {state.current === h.address && <span className="ml-auto text-amber-500">in use</span>}
              </button>
              <button type="button" aria-label={`Forget ${h.name}`} onClick={() => run(api.forgetHost(h.address))}>
                <Trash2 className="w-3.5 h-3.5 opacity-60" />
              </button>
            </div>
          ))}

          <div className="border-t border-slate-200 dark:border-white/10 pt-2 space-y-1.5">
            <div className="font-semibold">Connect to another machine</div>
            <select value={address} onChange={(e) => setAddress(e.target.value)} className={field} aria-label="Machine">
              <option value="">{peers.length ? 'Choose a machine' : 'No other machine is online'}</option>
              {peers.map((p) => (
                <option key={p.address} value={p.address}>
                  {p.name} ({p.address})
                </option>
              ))}
            </select>
            <input value={code} onChange={(e) => setCode(e.target.value)} placeholder="Code shown on that machine" className={`${field} font-mono`} />
            <button
              type="button"
              disabled={!address || !code.trim() || working}
              onClick={() => run(api.addHost(peers.find((p) => p.address === address)?.name ?? address, address, code))}
              className="h-8 px-3 rounded-lg bg-emerald-600 text-white font-semibold disabled:opacity-50"
            >
              {working ? 'Connecting...' : 'Connect'}
            </button>
          </div>

          <div className="border-t border-slate-200 dark:border-white/10 pt-2 space-y-1.5">
            <label className="flex items-center gap-2 font-semibold">
              <input type="checkbox" checked={state.wanted} disabled={working} onChange={(e) => run(api.setSharing(e.target.checked))} />
              Let my other machines connect here
            </label>
            {state.sharing && (
              <div className="rounded-lg border border-amber-500/40 p-2 space-y-1">
                <div>Address: <span className="font-mono select-all">{state.address}</span></div>
                <div>Code: <span className="font-mono select-all">{state.code}</span></div>
                <div className="opacity-70">
                  Anyone with this code, on your Tailscale network, can run approved commands on this computer.
                </div>
              </div>
            )}
            {state.sharing && (
              <label className="flex items-center gap-2">
                <input type="checkbox" checked={state.terminal} onChange={(e) => run(api.setRemoteTerminal(e.target.checked))} />
                Also allow terminals (full control of this computer)
              </label>
            )}
            {state.wanted && !state.sharing && <div className="text-red-500">Not listening. Is Tailscale connected?</div>}
          </div>
          {error && <div className="text-red-500">{error}</div>}
        </div>
      )}
    </div>
  );
}
