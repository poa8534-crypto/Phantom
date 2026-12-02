import { Lock, Minus, X } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { authApi } from './authApi';
import { formatWait, lockedMessage, passphraseProblem, type AuthStatus } from './lockState';

function win(action: (w: ReturnType<typeof getCurrentWindow>) => Promise<unknown>) {
  try {
    action(getCurrentWindow()).catch(() => {});
  } catch {
    /* not running inside the desktop app */
  }
}

const input =
  'w-full h-10 px-3 rounded-lg bg-white/5 border border-white/10 text-slate-100 text-sm outline-none focus:border-emerald-400/60 focus:bg-white/8 placeholder:text-slate-500';
const button =
  'w-full h-10 rounded-lg bg-emerald-500 text-[#04110b] text-sm font-semibold hover:bg-emerald-400 disabled:opacity-40 disabled:hover:bg-emerald-500 transition';

/** The whole window while Phantom is locked, or before its first passphrase is set. */
export function LockScreen({ status, onStatus }: { status: AuthStatus; onStatus: (s: AuthStatus) => void }) {
  const [passphrase, setPassphrase] = useState('');
  const [confirm, setConfirm] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Counts down locally between polls; Rust decides, this only shows it.
  const [wait, setWait] = useState(status.wait_s);
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => setWait(status.wait_s), [status.wait_s, status.failures]);
  useEffect(() => {
    if (wait <= 0) return;
    const t = setTimeout(() => setWait((w) => Math.max(0, w - 1)), 1000);
    return () => clearTimeout(t);
  }, [wait]);
  useEffect(() => field.current?.focus(), [status.state, busy]);

  const setup = status.state === 'setup';
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    if (setup) {
      const problem = passphraseProblem(passphrase, confirm);
      if (problem) return setError(problem);
    }
    setBusy(true);
    setError(null);
    try {
      onStatus(await (setup ? authApi.setPassphrase(passphrase) : authApi.unlock(passphrase)));
    } catch (err) {
      setError(String(err));
      authApi.status().then(onStatus).catch(() => {});
    } finally {
      setPassphrase('');
      setConfirm('');
      setBusy(false);
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-[#07090a] text-slate-200 select-none">
      <header data-tauri-drag-region className="h-9 shrink-0 flex items-center justify-end border-b border-white/8">
        <button type="button" onClick={() => win((w) => w.minimize())} title="Minimize" aria-label="Minimize"
          className="h-full w-11 flex items-center justify-center text-slate-400 hover:bg-white/10">
          <Minus className="w-4 h-4" />
        </button>
        <button type="button" onClick={() => win((w) => w.close())} title="Close" aria-label="Close"
          className="h-full w-11 flex items-center justify-center text-slate-400 hover:bg-red-600 hover:text-white">
          <X className="w-4 h-4" />
        </button>
      </header>
      <main data-tauri-drag-region className="flex-1 flex items-center justify-center p-6">
        <form onSubmit={submit} className="w-full max-w-sm flex flex-col gap-3">
          <div className="flex items-center gap-3 mb-2">
            <div className="w-10 h-10 rounded-xl bg-emerald-500/15 border border-emerald-500/40 text-emerald-300 flex items-center justify-center">
              <Lock className="w-5 h-5" />
            </div>
            <div>
              <h1 className="text-base font-semibold text-slate-100">{setup ? 'Set a passphrase' : 'Phantom'}</h1>
              <p className="text-xs text-slate-400">
                {setup ? 'Phantom asks for it at every start and after idle time.' : status.state === 'broken' ? 'The lock cannot be read.' : lockedMessage(status)}
              </p>
            </div>
          </div>

          {status.state === 'broken' ? (
            <p className="text-xs text-amber-300 leading-relaxed">
              The passphrase file is damaged or unreadable, so Phantom stays locked. To set a new passphrase:{' '}
              <code className="select-text break-all text-slate-200">{status.recovery}</code>
            </p>
          ) : (
            <>
              <input ref={field} type="password" autoComplete={setup ? 'new-password' : 'current-password'} value={passphrase}
                onChange={(e) => setPassphrase(e.target.value)} placeholder="Passphrase" aria-label="Passphrase"
                disabled={busy} className={input} />
              {setup && (
                <input type="password" autoComplete="new-password" value={confirm} onChange={(e) => setConfirm(e.target.value)}
                  placeholder="Again" aria-label="Passphrase again" disabled={busy} className={input} />
              )}
              <button type="submit" disabled={busy || !passphrase || (!setup && wait > 0)} className={button}>
                {busy ? 'Checking…' : setup ? 'Set and open' : wait > 0 ? `Wait ${formatWait(wait)}` : 'Unlock'}
              </button>
              {error && <p role="alert" className="text-xs text-red-300">{error}</p>}
              {!setup && status.failures > 0 && (
                <p className="text-xs text-slate-500">{status.failures} wrong {status.failures === 1 ? 'attempt' : 'attempts'} in a row.</p>
              )}
              <p className="text-[11px] text-slate-500 leading-relaxed">
                {setup
                  ? 'It locks this window only; your data is not encrypted with it, so a forgotten passphrase loses nothing. '
                  : 'Forgot it? '}
                {setup ? 'To reset it later: ' : ''}
                <code className="select-text break-all text-slate-400">{status.recovery}</code>
              </p>
            </>
          )}
        </form>
      </main>
    </div>
  );
}
