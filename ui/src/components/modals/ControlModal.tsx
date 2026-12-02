import { X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, type Attached } from '../../api';

interface Props {
  open: boolean;
  onClose: () => void;
  /** The chosen model runs on this computer. */
  local: boolean;
  onAsk: (question: string) => void;
}

const button =
  'h-8 px-3 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[12px] disabled:opacity-50';
const field =
  'h-8 px-2.5 rounded-lg bg-white dark:bg-[#0d1110] border border-slate-300 dark:border-white/12 text-[12px] text-slate-900 dark:text-slate-100';

/**
 * "Control": choose what of this desktop the assistant sees. It can then suggest one action,
 * which waits on a card in the chat like any command.
 */
export function ControlModal({ open, onClose, local, onAsk }: Props) {
  const [apps, setApps] = useState<string[]>([]);
  const [app, setApp] = useState('');
  const [attached, setAttached] = useState<Attached | null>(null);
  const [question, setQuestion] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  const run = async (action: () => Promise<Attached | null>) => {
    setBusy(true);
    setError('');
    try {
      setAttached(await action());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    setError('');
    api.desktopApps()
      .then((names) => {
        setApps(names);
        setApp((old) => (names.includes(old) ? old : (names[0] ?? '')));
      })
      .catch((e) => setError(String(e)));
    api.desktopState().then(setAttached).catch(() => {});
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [open, onClose]);
  if (!open) return null;

  return (
    <div data-covers className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
      <div role="dialog" aria-modal="true" aria-label="Control this desktop" className="w-full max-w-xl max-h-full flex flex-col gap-3 overflow-y-auto rounded-2xl bg-slate-50 dark:bg-[#0b0f0e] border border-slate-200 dark:border-white/10 p-4 text-xs text-slate-700 dark:text-slate-200">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">Control this desktop</h3>
          <button type="button" onClick={onClose} aria-label="Close">
            <X className="w-4 h-4" />
          </button>
        </div>
        <p className="text-slate-500">
          Show the assistant an app. It may suggest one action, such as a click or typing into a field, which you approve in the chat. Phantom, Claude and terminals are never touched.
        </p>
        <div className="flex flex-wrap gap-2">
          <select aria-label="App" className={`${field} min-w-[160px]`} value={app} onChange={(e) => setApp(e.target.value)}>
            {apps.map((a) => (
              <option key={a} value={a}>{a}</option>
            ))}
          </select>
          <button type="button" className={button} disabled={busy || !app} onClick={() => run(() => api.desktopLook(app))}>Look</button>
          <button type="button" className={button} disabled={busy || !app} onClick={() => run(() => api.desktopShot(app))}>Picture of app</button>
          <button type="button" className={button} disabled={busy} title="Every window that is visible is in it" onClick={() => run(() => api.desktopShot(''))}>Picture of whole screen</button>
        </div>
        {error && <p className="text-red-500 [overflow-wrap:anywhere]">{error}</p>}
        {attached && (
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span>
                {attached.app} goes with your question to {local ? 'a model on this computer' : 'Claude: it leaves this computer'}.
              </span>
              <button type="button" className={button} onClick={() => run(() => api.desktopDrop())}>Drop it</button>
            </div>
            {attached.picture ? (
              <img alt="What will be sent" src={`data:image/jpeg;base64,${attached.picture}`} className="max-h-56 rounded-lg border border-slate-200 dark:border-white/10" />
            ) : (
              <pre className="max-h-56 overflow-auto p-2 rounded-lg bg-white dark:bg-black/40 font-mono text-[11px] whitespace-pre-wrap [overflow-wrap:anywhere]">{attached.text}</pre>
            )}
          </div>
        )}
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (!question.trim() || !attached) return;
            onAsk(question.trim());
            setQuestion('');
            onClose();
          }}
        >
          <input aria-label="Question" className={`${field} flex-1`} placeholder="What should it do?" value={question} onChange={(e) => setQuestion(e.target.value)} />
          <button type="submit" className={button} disabled={busy || !question.trim() || !attached}>Ask</button>
        </form>
      </div>
    </div>
  );
}
