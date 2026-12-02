import { Check, Copy, Flag, KeyRound, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Challenge } from '../../types';

interface FlagsNotesTabProps {
  challenge: Challenge;
  onAddFlag: (value: string, source: string) => void;
  onCopyText: (val: string) => void;
  onFlagState: (value: string, state: string) => void;
}

export function FlagsNotesTab({
  challenge,
  onAddFlag,
  onCopyText,
  onFlagState,
}: FlagsNotesTabProps) {
  const [newFlag, setNewFlag] = useState('');
  const [newFlagSource, setNewFlagSource] = useState('Entered by me');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-16 space-y-4">
      {/* Discovered Flags Vault */}
      <div className="rounded-2xl bg-white dark:bg-[#0f1513] border border-slate-200 dark:border-white/10 p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold text-slate-900 dark:text-slate-100">
              Discovered Flags &amp; Run Provenance
            </h2>
            <p className="text-[11.5px] text-slate-500 dark:text-slate-400 mt-0.5">
              Flag-shaped strings from files, pages, tool output and the decoder. Check them: some may be decoys.
            </p>
          </div>
          <span className="text-[11px] font-mono font-semibold text-red-600 dark:text-red-300 tabular-nums">
            {challenge.flags.length} Flag(s)
          </span>
        </div>

        <div className="space-y-2">
          {challenge.flags.length === 0 ? (
            <div className="p-4 rounded-xl bg-slate-50 dark:bg-[#0a0e0d] border border-dashed border-slate-300 dark:border-white/10 text-xs text-slate-500 dark:text-slate-400 text-center">
              No flags yet.
            </div>
          ) : (
            challenge.flags.map((f) => (
              <div
                key={f.id}
                className="p-3 rounded-xl bg-slate-50 dark:bg-[#0a0e0d] border border-slate-200 dark:border-white/10 flex items-center justify-between gap-3"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="flex items-center gap-2">
                    <Flag className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400 shrink-0" />
                    <code className="font-mono text-xs font-bold text-emerald-700 dark:text-emerald-300 select-all truncate">
                      {f.value}
                    </code>
                  </div>
                  <div className="text-[11px] font-mono text-slate-500 dark:text-slate-500 truncate">
                    {f.source}
                  </div>
                </div>

                <select
                  aria-label="Flag state"
                  value={f.state}
                  onChange={(e) => onFlagState(f.value, e.target.value)}
                  className="h-7 px-1.5 rounded-lg bg-white dark:bg-white/5 border border-slate-300 dark:border-white/10 text-[11px] text-slate-700 dark:text-emerald-300"
                >
                  <option value="candidate">candidate</option>
                  <option value="verified">verified</option>
                  <option value="submitted">submitted</option>
                  <option value="rejected">rejected</option>
                </select>
                <button
                  type="button"
                  onClick={() => {
                    onCopyText(f.value);
                    setCopiedId(f.id);
                    setTimeout(() => setCopiedId(null), 1400);
                  }}
                  className="h-7 px-2.5 rounded-lg bg-white dark:bg-white/5 border border-slate-300 dark:border-white/10 text-xs font-mono text-slate-700 dark:text-emerald-300 flex items-center gap-1 shrink-0 hover:border-emerald-500 transition"
                >
                  {copiedId === f.id ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                  <span>{copiedId === f.id ? 'Copied' : 'Copy'}</span>
                </button>
              </div>
            ))
          )}
        </div>

        {/* Add Flag Form */}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!newFlag.trim()) return;
            onAddFlag(newFlag.trim(), newFlagSource.trim() || 'Manual Entry');
            setNewFlag('');
          }}
          className="pt-2 border-t border-slate-200 dark:border-white/10 flex flex-wrap gap-2"
        >
          <input
            type="text"
            value={newFlag}
            onChange={(e) => setNewFlag(e.target.value)}
            placeholder="CTF{...}"
            className="flex-1 min-w-[160px] h-8 px-3 rounded-lg bg-slate-50 dark:bg-[#0a0e0d] border border-slate-300 dark:border-white/10 font-mono text-xs text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
          />
          <input
            type="text"
            value={newFlagSource}
            onChange={(e) => setNewFlagSource(e.target.value)}
            placeholder="Source"
            className="w-40 h-8 px-3 rounded-lg bg-slate-50 dark:bg-[#0a0e0d] border border-slate-300 dark:border-white/10 font-mono text-xs text-slate-700 dark:text-slate-300 focus:outline-none focus:border-emerald-500"
          />
          <button
            type="submit"
            className="h-8 px-3 rounded-lg bg-emerald-600 hover:bg-emerald-500 dark:bg-emerald-500 dark:hover:bg-emerald-400 text-white dark:text-slate-950 font-semibold text-xs flex items-center gap-1 transition"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>Add Flag</span>
          </button>
        </form>
      </div>
    </div>
  );
}
