import { invoke } from '@tauri-apps/api/core';
import { ShieldAlert, ShieldCheck, X } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { ArtexDefender } from './ArtexDefender';
import { ACTION_LABEL, actionsFor, sortAlerts, timeOf, type GuardAction, type GuardStatus } from '../security/guard';

const guardCall = <T,>(command: string, args: Record<string, unknown> = {}) => invoke<T>('call', { command, args });

const COMMAND: Record<GuardAction, string> = {
  dismiss: 'guard_dismiss',
  'accept-changes': 'guard_accept_changes',
  'fix-permissions': 'guard_fix_permissions',
};

/** Security alerts from the guard: a shield in the corner and a panel. */
export function SecurityGuard() {
  const [status, setStatus] = useState<GuardStatus | null>(null);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState('');
  // undefined: closed; null: self-test; a number: investigate that alert.
  const [artexFor, setArtexFor] = useState<number | null | undefined>(undefined);
  const seen = useRef(new Set<number>());

  const refresh = useCallback((command = 'guard_status', args: Record<string, unknown> = {}) => {
    guardCall<GuardStatus>(command, args)
      .then((s) => {
        setError('');
        setStatus(s);
        // A new intrusion opens the panel; the responses have already run in the backend.
        const fresh = s.alerts.filter((a) => !seen.current.has(a.id));
        fresh.forEach((a) => seen.current.add(a.id));
        if (fresh.some((a) => a.intrusion)) setOpen(true);
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    refresh();
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') refresh();
    }, 15000);
    return () => clearInterval(timer);
  }, [refresh]);

  const alerts = sortAlerts(status?.alerts ?? []);
  const intrusions = alerts.filter((a) => a.intrusion).length;

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-label="Security"
        title={alerts.length ? `${alerts.length} security alert(s)` : 'Security: no alerts'}
        className={`fixed bottom-3 left-3 z-40 w-8 h-8 rounded-full flex items-center justify-center border shadow ${
          intrusions
            ? 'bg-red-600 text-white border-red-400 animate-pulse'
            : alerts.length
              ? 'bg-amber-500 text-white border-amber-300'
              : 'bg-white/80 dark:bg-[#0f1513] text-emerald-600 dark:text-emerald-400 border-slate-200 dark:border-white/10'
        }`}
      >
        {alerts.length ? <ShieldAlert className="w-4 h-4" /> : <ShieldCheck className="w-4 h-4" />}
      </button>

      {open && (
        <div data-covers className="fixed bottom-14 left-3 z-50 w-[min(28rem,calc(100vw-1.5rem))] max-h-[70vh] overflow-y-auto rounded-2xl smoked-glass-heavy border border-slate-200 dark:border-white/10 p-4 space-y-3 text-xs text-slate-700 dark:text-slate-200 shadow-xl">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">Security</h3>
            <div className="flex items-center gap-2">
              <button type="button" className="underline" onClick={() => refresh('guard_scan')}>
                Check now
              </button>
              <button type="button" className="underline" onClick={() => setArtexFor(null)}>
                Self-test with ARTEX
              </button>
              <button type="button" onClick={() => setOpen(false)} aria-label="Close">
                <X className="w-4 h-4" />
              </button>
            </div>
          </div>
          {error && <p className="text-red-500 break-words">{error}</p>}
          {!alerts.length && <p>No alerts. Tool definitions, scripts, folders, listeners and ARTEX are checked every minute.</p>}
          {alerts.map((a) => (
            <div
              key={a.id}
              className={`rounded-xl border p-3 space-y-1.5 ${a.intrusion ? 'border-red-500/60' : 'border-amber-500/60'}`}
            >
              <div className="flex justify-between gap-2">
                <span className="font-semibold">{a.title}</span>
                <span className="opacity-60 shrink-0">{timeOf(a.at)}</span>
              </div>
              {a.display.length > 0 && (
                <ul className="font-mono text-[11px] break-all opacity-90">
                  {a.display.slice(0, 12).map((d, i) => (
                    <li key={i}>{d}</li>
                  ))}
                </ul>
              )}
              {a.facts.length > 0 && (
                <p className="font-mono text-[11px] opacity-70 break-all">{a.facts.join(' · ')}</p>
              )}
              <p className="opacity-70">Done automatically: {a.responses.join(', ')}.</p>
              <div className="flex flex-wrap gap-2 pt-1">
                {actionsFor(a).map((action) => (
                  <button
                    key={action}
                    type="button"
                    className="px-2 py-1 rounded-lg border border-slate-300 dark:border-white/15 hover:bg-slate-100 dark:hover:bg-white/5"
                    onClick={() => refresh(COMMAND[action], { alert: a.id })}
                  >
                    {ACTION_LABEL[action]}
                  </button>
                ))}
                <button
                  type="button"
                  className="px-2 py-1 rounded-lg border border-red-400/60 hover:bg-red-500/10"
                  onClick={() => setArtexFor(a.id)}
                >
                  Investigate with ARTEX
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
      {artexFor !== undefined && (
        <ArtexDefender alertId={artexFor} artex={status?.artex} onClose={() => setArtexFor(undefined)} />
      )}
    </>
  );
}
