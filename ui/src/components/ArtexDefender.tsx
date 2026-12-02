import { invoke } from '@tauri-apps/api/core';
import { X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ArtexState } from '../security/guard';

const artexCall = <T,>(command: string, args: Record<string, unknown> = {}) => invoke<T>('call', { command, args });

/**
 * "Investigate with ARTEX" (an alert id) or "Self-test with ARTEX" (no id).
 * Every step here is a separate click; nothing starts when the dialog opens.
 * The brief comes from the backend, built only from facts Phantom produced itself.
 */
export function ArtexDefender({
  alertId,
  artex,
  onClose,
}: {
  alertId: number | null;
  artex: ArtexState | undefined;
  onClose: () => void;
}) {
  const [brief, setBrief] = useState('');
  const [warning, setWarning] = useState('');
  const [password, setPassword] = useState('');
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(false);
  const args = alertId === null ? {} : { alert: alertId };

  useEffect(() => {
    artexCall<{ brief: string; warning: string }>('artex_brief', alertId === null ? {} : { alert: alertId })
      .then((r) => {
        setBrief(r.brief);
        setWarning(r.warning);
      })
      .catch((e) => setMessage(String(e)));
  }, [alertId]);

  const step = (command: string, extra: Record<string, unknown>, done: (r: Record<string, unknown>) => string) => {
    setBusy(true);
    setMessage('');
    artexCall<Record<string, unknown>>(command, { ...args, ...extra })
      .then((r) => setMessage(done(r)))
      .catch((e) => setMessage(String(e)))
      .finally(() => setBusy(false));
  };

  const button =
    'px-2.5 py-1.5 rounded-lg border border-slate-300 dark:border-white/15 hover:bg-slate-100 dark:hover:bg-white/5 disabled:opacity-50';

  return (
    <div data-covers className="fixed inset-0 z-[60] bg-black/75 flex items-center justify-center p-4">
      <div className="w-full max-w-2xl max-h-[90vh] overflow-y-auto rounded-2xl smoked-glass-heavy border border-slate-200 dark:border-white/10 p-5 space-y-3 text-xs text-slate-700 dark:text-slate-200">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
            {alertId === null ? 'Self-test with ARTEX' : 'Investigate with ARTEX'}
          </h3>
          <button type="button" onClick={onClose} aria-label="Close">
            <X className="w-4 h-4" />
          </button>
        </div>
        <p className="rounded-lg border border-amber-500/60 bg-amber-500/10 p-2.5 text-amber-800 dark:text-amber-200">
          {warning || 'Phantom’s approvals do not cover what ARTEX does inside itself.'} Its only target here is this
          computer (127.0.0.1).
        </p>
        <p>
          The brief below is written by Phantom from its own facts only. ARTEX is{' '}
          {artex?.running ? 'running (started by Phantom)' : artex?.portOpen ? 'running (started outside Phantom)' : 'not running'}.
        </p>
        <textarea
          readOnly
          value={brief}
          className="w-full h-56 font-mono text-[11px] rounded-lg border border-slate-300 dark:border-white/15 bg-transparent p-2"
        />
        <div className="flex flex-wrap gap-2">
          <button type="button" className={button} disabled={!brief} onClick={() => navigator.clipboard.writeText(brief).then(() => setMessage('Brief copied.'))}>
            Copy brief
          </button>
          <button
            type="button"
            className={button}
            disabled={busy}
            onClick={() =>
              step('artex_start', {}, (r) =>
                r.already
                  ? 'ARTEX is already running; its page is opening in the browser.'
                  : 'ARTEX is starting; its page opens in the browser when it is ready. On first use its setup token is in artex-launch.log in Phantom’s data folder.',
              )
            }
          >
            Start ARTEX and open its page
          </button>
          {artex?.running && (
            <button type="button" className={button} disabled={busy} onClick={() => step('artex_stop', {}, (r) => (r.stopped ? 'ARTEX stopped.' : 'Nothing to stop.'))}>
              Stop ARTEX
            </button>
          )}
        </div>
        <div className="border-t border-slate-200 dark:border-white/10 pt-3 space-y-2">
          <p>
            Either paste the brief into a new task on ARTEX&rsquo;s page, or let Phantom send it: type your ARTEX password (used
            for this one request, not saved). The task is limited to 127.0.0.1 and localhost by ARTEX&rsquo;s allow rules.
          </p>
          <div className="flex gap-2">
            <input
              type="password"
              autoComplete="off"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="ARTEX password"
              className="flex-1 rounded-lg border border-slate-300 dark:border-white/15 bg-transparent px-2 py-1.5"
            />
            <button
              type="button"
              className={button}
              disabled={busy || !password || !brief}
              onClick={() => {
                const p = password;
                setPassword('');
                step('artex_submit', { password: p }, (r) => `Sent to ARTEX as task ${String(r.task ?? '')}. Follow it on ARTEX’s page.`);
              }}
            >
              Send as an ARTEX task
            </button>
          </div>
        </div>
        {message && <p className="break-words">{message}</p>}
      </div>
    </div>
  );
}
