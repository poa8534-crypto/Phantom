import { Lock } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { authApi } from './authApi';
import { passphraseProblem } from './lockState';

const IDLE_CHOICES = [5, 10, 15, 30, 60, 120, 240];

/** The title bar's lock: lock now, the idle time, and changing the passphrase. */
export function LockButton() {
  const [open, setOpen] = useState(false);
  const [idle, setIdle] = useState<number | null>(null);
  const [changing, setChanging] = useState(false);
  const [old, setOld] = useState('');
  const [next, setNext] = useState('');
  const [again, setAgain] = useState('');
  const [message, setMessage] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    authApi.status().then((s) => setIdle(s.idle_minutes)).catch(() => {});
    const away = (e: PointerEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener('pointerdown', away);
    return () => window.removeEventListener('pointerdown', away);
  }, [open]);

  useEffect(() => {
    if (open) return;
    setChanging(false);
    setOld('');
    setNext('');
    setAgain('');
    setMessage(null);
  }, [open]);

  const chooseIdle = (minutes: number) => {
    setIdle(minutes);
    authApi.setIdleMinutes(minutes).catch((e) => setMessage(String(e)));
  };

  const change = async (e: FormEvent) => {
    e.preventDefault();
    const problem = passphraseProblem(next, again);
    if (problem) return setMessage(problem);
    try {
      await authApi.changePassphrase(old, next);
      setMessage('Passphrase changed.');
      setChanging(false);
    } catch (err) {
      setMessage(String(err));
    } finally {
      setOld('');
      setNext('');
      setAgain('');
    }
  };

  const field =
    'w-full h-8 px-2 rounded-md bg-white/5 border border-slate-300 dark:border-white/10 text-[12px] outline-none focus:border-emerald-400/60';
  const item = 'w-full text-left px-3 py-1.5 rounded-md text-[12px] hover:bg-slate-200/80 dark:hover:bg-white/10';

  return (
    <div ref={box} className="relative mr-1">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        title="Lock (Ctrl+Shift+L)"
        aria-label="Lock"
        aria-expanded={open}
        className="h-7 w-7 rounded-md flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-slate-200/80 dark:hover:bg-white/10 hover:text-slate-900 dark:hover:text-slate-100 transition"
      >
        <Lock className="w-4 h-4" />
      </button>
      {open && (
        <div data-covers className="absolute right-0 top-8 z-50 w-64 p-1.5 rounded-lg border border-slate-200 dark:border-white/10 bg-white dark:bg-[#0d1110] shadow-xl text-slate-700 dark:text-slate-200">
          <button type="button" className={item} onClick={() => authApi.lock().catch(() => {})}>
            Lock now <span className="float-right text-slate-400">Ctrl+Shift+L</span>
          </button>
          <label className="flex items-center justify-between px-3 py-1.5 text-[12px]">
            Lock after idle
            <select
              value={idle ?? ''}
              onChange={(e) => chooseIdle(Number(e.target.value))}
              className="h-7 rounded-md bg-transparent border border-slate-300 dark:border-white/10 text-[12px] px-1"
            >
              {idle !== null && !IDLE_CHOICES.includes(idle) && <option value={idle}>{idle} min</option>}
              {IDLE_CHOICES.map((m) => (
                <option key={m} value={m} className="text-slate-900">
                  {m < 60 ? `${m} min` : `${m / 60} h`}
                </option>
              ))}
            </select>
          </label>
          {changing ? (
            <form onSubmit={change} className="flex flex-col gap-1.5 px-2 py-1.5">
              <input type="password" autoComplete="current-password" placeholder="Current passphrase" value={old} onChange={(e) => setOld(e.target.value)} className={field} />
              <input type="password" autoComplete="new-password" placeholder="New passphrase" value={next} onChange={(e) => setNext(e.target.value)} className={field} />
              <input type="password" autoComplete="new-password" placeholder="New passphrase again" value={again} onChange={(e) => setAgain(e.target.value)} className={field} />
              <button type="submit" disabled={!old || !next} className="h-8 rounded-md bg-emerald-500 text-[#04110b] text-[12px] font-semibold disabled:opacity-40">
                Change
              </button>
            </form>
          ) : (
            <button type="button" className={item} onClick={() => setChanging(true)}>
              Change passphrase…
            </button>
          )}
          {message && <p className="px-3 py-1 text-[11.5px] text-slate-500 dark:text-slate-400">{message}</p>}
        </div>
      )}
    </div>
  );
}
