import { ScanSearch } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, type ScanOptions } from '../api';
import type { Challenge } from '../types';

type Depth = 'quick' | 'standard' | 'deep';
const NAMES: Record<Depth, { label: string; note: string }> = {
  quick: { label: 'Quick', note: 'headers, software, common ports' },
  standard: { label: 'Standard', note: 'adds known misconfigurations and hidden paths' },
  deep: { label: 'Deep', note: 'adds vulnerability templates and every port' },
};

/** After the target is confirmed: pick how thorough the first check is. The steps are listed before any is stored,
 *  and stored ones still wait for your approval one by one. */
export function ScanCard({ challenge, busy, onChosen }: { challenge: Challenge; busy: boolean; onChosen: (depth: Depth) => void }) {
  const v = challenge.verification;
  const web = /^https?:\/\//i.test(challenge.targetUrl ?? '');
  const show = v?.state === 'verified' && web && challenge.experiments.length === 0;
  const [options, setOptions] = useState<ScanOptions | null>(null);
  const [open, setOpen] = useState<Depth>('standard');
  useEffect(() => {
    if (!show) return;
    let alive = true;
    api.scanOptions(challenge.id).then((o) => alive && setOptions(o)).catch(() => alive && setOptions(null));
    return () => {
      alive = false;
    };
  }, [show, challenge.id]);
  if (!show) return null;
  if (options?.page) {
    // The address is a page that describes the task: it is read and solved, not scanned.
    return (
      <div className="mx-auto w-full max-w-3xl rounded-xl border border-emerald-500/40 px-3.5 py-3 text-[12.5px] text-slate-800 dark:text-slate-100">
        <div className="flex items-center gap-2 font-medium">
          <ScanSearch className="w-4 h-4 text-emerald-600" /> This address is a challenge page
        </div>
        <div className="mt-1 text-slate-500">
          It is read and solved, not scanned, so no scan is offered. “Start investigating” reads the page and works on what it asks.
        </div>
      </div>
    );
  }
  return (
    <div className="mx-auto w-full max-w-3xl rounded-xl border border-emerald-500/40 px-3.5 py-3 space-y-2 text-[12.5px] text-slate-800 dark:text-slate-100">
      <div className="flex items-center gap-2 font-medium">
        <ScanSearch className="w-4 h-4 text-emerald-600" /> How thorough should the first check be?
      </div>
      <div className="flex flex-wrap gap-2">
        {(Object.keys(NAMES) as Depth[]).map((d) => (
          <button
            key={d}
            type="button"
            onMouseEnter={() => setOpen(d)}
            onFocus={() => setOpen(d)}
            onClick={() => onChosen(d)}
            disabled={busy || !options || options[d].length === 0}
            className="h-8 px-3 rounded-lg border border-slate-300 dark:border-white/15 hover:border-emerald-500 text-xs font-medium disabled:opacity-50"
          >
            {NAMES[d].label}
          </button>
        ))}
      </div>
      <div className="text-slate-500">{NAMES[open].note}. Nothing runs until you approve each step.</div>
      {options && (
        <ol className="space-y-0.5 font-mono text-[11px] text-slate-600 dark:text-slate-300 list-decimal pl-4">
          {options[open].map((s) => (
            <li key={s.command} title={s.why}>
              {s.command}
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
