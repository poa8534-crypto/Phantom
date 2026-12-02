import { Camera, RotateCw, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, type WindowInfo } from '../../api';
import type { Challenge } from '../../types';

interface ScreenCaptureModalProps {
  open: boolean;
  challenge: Challenge;
  local: boolean;
  onClose: () => void;
  onSendCapture: (note: string, imageBase64: string) => void;
}

/** Pick a window, look at the picture, and only then send it. */
export function ScreenCaptureModal({ open, local, onClose, onSendCapture }: ScreenCaptureModalProps) {
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [image, setImage] = useState('');
  const [note, setNote] = useState('What does this show, and what should I try next?');
  const [error, setError] = useState('');

  const refresh = () => {
    setError('');
    setImage('');
    api.windows().then(setWindows).catch((e) => setError(String(e)));
  };
  useEffect(() => {
    if (open) refresh();
  }, [open]);
  if (!open) return null;

  return (
    <div data-covers className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4">
      <div className="w-full max-w-2xl max-h-full overflow-y-auto rounded-2xl smoked-glass-heavy border border-slate-200 dark:border-white/10 p-5 space-y-3 text-xs text-slate-700 dark:text-slate-200">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100 flex items-center gap-2">
            <Camera className="w-4 h-4" /> Screen capture
          </h3>
          <div className="flex items-center gap-3">
            <button type="button" onClick={refresh} aria-label="Refresh">
              <RotateCw className="w-4 h-4" />
            </button>
            <button type="button" onClick={onClose} aria-label="Close">
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>
        <p>
          Choose a window. Anything lying on top of it is captured too, so check the picture before
          sending.
        </p>
        <div className="max-h-36 overflow-y-auto space-y-1">
          {windows.map((w) => (
            <button
              key={w.id}
              type="button"
              onClick={() => api.capture(w.id).then(setImage).catch((e) => setError(String(e)))}
              className="w-full text-left px-3 py-1.5 rounded-lg border border-slate-200 dark:border-white/10 hover:border-emerald-500 truncate font-mono"
            >
              {w.application || 'window'} · {w.title}
            </button>
          ))}
        </div>
        {error && <p className="text-red-500">{error}</p>}
        {image && (
          <>
            <img
              src={`data:image/jpeg;base64,${image}`}
              alt="Preview of the captured window"
              className="w-full rounded-lg border border-slate-200 dark:border-white/10"
            />
            <textarea
              rows={2}
              value={note}
              onChange={(e) => setNote(e.target.value)}
              className="w-full p-2 rounded-lg bg-slate-50 dark:bg-[#0a0e0d] border border-slate-300 dark:border-white/10"
            />
            <div className="flex items-center justify-between gap-2">
              <span className={local ? '' : 'text-amber-600 dark:text-amber-300 font-semibold'}>
                {local ? 'Stays on your own computers.' : 'This picture will be sent to Anthropic.'}
              </span>
              <button
                type="button"
                disabled={!note.trim()}
                onClick={() => {
                  onSendCapture(note.trim(), image);
                  setImage('');
                  onClose();
                }}
                className="h-8 px-4 rounded-lg bg-emerald-600 text-white font-semibold disabled:opacity-50"
              >
                Send to model
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
