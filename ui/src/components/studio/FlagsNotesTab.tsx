import { Check, Copy, Flag, KeyRound, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Challenge } from '../../types';

interface FlagsNotesTabProps {
  challenge: Challenge;
  onSaveNotes: (id: string, notes: string) => Promise<boolean>;
  onAddFlag: (value: string, source: string) => void;
  onDecodeCipher: (payload: string, method: string) => Promise<{ methodUsed: string; decoded: string }>;
  onCopyText: (val: string) => void;
  onFlagState: (value: string, state: string) => void;
}

export function FlagsNotesTab({
  challenge,
  onSaveNotes,
  onAddFlag,
  onDecodeCipher,
  onCopyText,
  onFlagState,
}: FlagsNotesTabProps) {
  const [notes, setNotes] = useState(challenge.notes);
  const [notesStatus, setNotesStatus] = useState('Saved on this computer');
  const [newFlag, setNewFlag] = useState('');
  const [newFlagSource, setNewFlagSource] = useState('Entered by me');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const [cipherInput, setCipherInput] = useState('');
  const [cipherMethod, setCipherMethod] = useState('auto');
  const [cipherOutput, setCipherOutput] = useState<string | null>(null);

  // Text typed but not yet saved, with the challenge it belongs to.
  const unsaved = useRef<{ id: string; text: string } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const flush = () => {
    clearTimeout(timer.current);
    const pending = unsaved.current;
    if (!pending) return;
    unsaved.current = null;
    onSaveNotes(pending.id, pending.text).then((ok) => {
      setNotesStatus(ok ? 'Saved' : 'Not saved');
      if (!ok) unsaved.current ??= pending;
    });
  };
  const edit = (text: string) => {
    setNotes(text);
    setNotesStatus('Saving...');
    unsaved.current = { id: challenge.id, text };
    clearTimeout(timer.current);
    timer.current = setTimeout(flush, 550);
  };

  // Save before leaving the tab or the challenge.
  useEffect(() => flush, [challenge.id]);
  // Take the stored text unless something newer is being typed.
  useEffect(() => {
    if (!unsaved.current) setNotes(challenge.notes);
  }, [challenge.id, challenge.notes]);

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-16 space-y-4">
      {/* Discovered Flags Vault */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
              Discovered Flags &amp; Run Provenance
            </h2>
            <p className="text-[11.5px] text-slate-500 dark:text-emerald-300/70 mt-0.5">
              Flag-shaped strings from files, pages, tool output and the decoder. Check them: some may be decoys.
            </p>
          </div>
          <span className="text-[11px] font-mono font-semibold text-red-600 dark:text-red-300 tabular-nums">
            {challenge.flags.length} Flag(s)
          </span>
        </div>

        <div className="space-y-2">
          {challenge.flags.length === 0 ? (
            <div className="p-4 rounded-xl bg-slate-50 dark:bg-[#030504] border border-dashed border-slate-300 dark:border-emerald-500/25 text-xs text-slate-500 dark:text-emerald-300/70 text-center">
              No flags yet.
            </div>
          ) : (
            challenge.flags.map((f) => (
              <div
                key={f.id}
                className="p-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-200 dark:border-emerald-500/25 flex items-center justify-between gap-3"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="flex items-center gap-2">
                    <Flag className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400 shrink-0" />
                    <code className="font-mono text-xs font-bold text-emerald-700 dark:text-emerald-300 select-all truncate">
                      {f.value}
                    </code>
                  </div>
                  <div className="text-[11px] font-mono text-slate-500 dark:text-emerald-400/70 truncate">
                    {f.source}
                  </div>
                </div>

                <select
                  aria-label="Flag state"
                  value={f.state}
                  onChange={(e) => onFlagState(f.value, e.target.value)}
                  className="h-7 px-1.5 rounded-lg bg-white dark:bg-emerald-950/70 border border-slate-300 dark:border-emerald-500/35 text-[11px] text-slate-700 dark:text-emerald-300"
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
                  className="h-7 px-2.5 rounded-lg bg-white dark:bg-emerald-950/70 border border-slate-300 dark:border-emerald-500/35 text-xs font-mono text-slate-700 dark:text-emerald-300 flex items-center gap-1 shrink-0 hover:border-emerald-500 transition"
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
          className="pt-2 border-t border-slate-200 dark:border-emerald-500/20 flex flex-wrap gap-2"
        >
          <input
            type="text"
            value={newFlag}
            onChange={(e) => setNewFlag(e.target.value)}
            placeholder="CTF{...}"
            className="flex-1 min-w-[160px] h-8 px-3 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 font-mono text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
          />
          <input
            type="text"
            value={newFlagSource}
            onChange={(e) => setNewFlagSource(e.target.value)}
            placeholder="Source"
            className="w-40 h-8 px-3 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 font-mono text-xs text-slate-700 dark:text-emerald-200 focus:outline-none focus:border-emerald-500"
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

      {/* Quick Cipher Decoder */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-2.5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <KeyRound className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
            <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
              Quick Cipher &amp; Token Decoder
            </h2>
          </div>
          <span className="text-[11px] font-mono text-slate-500 dark:text-emerald-400/70">
            Base64 · Hex · JWT · ROT13 · XOR
          </span>
        </div>

        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!cipherInput.trim()) return;
            const res = await onDecodeCipher(cipherInput, cipherMethod);
            setCipherOutput(`[${res.methodUsed}] ${res.decoded}`);
          }}
          className="flex flex-wrap gap-2"
        >
          <input
            type="text"
            value={cipherInput}
            onChange={(e) => setCipherInput(e.target.value)}
            placeholder="Paste encoded payload, JWT, or hex string..."
            className="flex-1 min-w-[200px] h-8 px-3 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 font-mono text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
          />
          <select
            value={cipherMethod}
            onChange={(e) => setCipherMethod(e.target.value)}
            aria-label="Cipher method"
            className="h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 font-mono text-xs text-slate-800 dark:text-emerald-200 focus:outline-none"
          >
            <option value="auto">Auto Detect</option>
            <option value="base64">Base64</option>
            <option value="hex">Hex</option>
            <option value="jwt">JWT</option>
            <option value="rot13">ROT13</option>
            <option value="url">URL Decode</option>
            <option value="xor">1-Byte XOR</option>
          </select>
          <button
            type="submit"
            className="h-8 px-3.5 rounded-lg bg-slate-900 dark:bg-emerald-950 hover:bg-slate-800 dark:hover:bg-emerald-900 border border-slate-700 dark:border-emerald-500/40 text-white dark:text-emerald-300 font-semibold text-xs transition"
          >
            Decode
          </button>
        </form>

        {cipherOutput && (
          <pre className="p-2.5 rounded-xl bg-slate-900 dark:bg-[#030504] border border-slate-700 dark:border-emerald-500/20 font-mono text-[11px] text-emerald-300 overflow-x-auto whitespace-pre-wrap">
            {cipherOutput}
          </pre>
        )}
      </div>

      {/* Analyst Investigation Notes */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-2">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
            Investigation Notes
          </h2>
          <span className="text-[11px] font-mono text-emerald-700 dark:text-emerald-400/80">
            {notesStatus}
          </span>
        </div>
        <textarea
          rows={3}
          value={notes}
          onChange={(e) => edit(e.target.value)}
          className="w-full p-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 focus:border-emerald-500 focus:outline-none text-xs text-slate-800 dark:text-emerald-100 leading-relaxed"
          placeholder="Document discovered routes, credentials, and exploit hypotheses..."
        />
      </div>

      {/* Execution History */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-2.5">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
            Execution History
          </h2>
          <span className="text-[11px] font-mono text-slate-500 dark:text-emerald-400/65">
            Saved on this computer
          </span>
        </div>
        {challenge.executionHistory.length === 0 ? (
          <p className="text-xs text-slate-500 dark:text-emerald-300/60">
            No runs logged yet.
          </p>
        ) : (
          <div className="space-y-2">
            {challenge.executionHistory.map((item) => (
              <div
                key={item.id}
                className="p-2.5 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-200 dark:border-emerald-500/20 flex items-start justify-between gap-2 text-xs"
              >
                <div>
                  <div className="font-semibold text-slate-800 dark:text-emerald-100">
                    {item.label}
                  </div>
                  <div className="text-[11px] text-slate-600 dark:text-emerald-300/75 mt-0.5">
                    {item.detail}
                  </div>
                </div>
                <span className="font-mono text-[10.5px] text-slate-400 dark:text-emerald-400/60 shrink-0 tabular-nums">
                  {item.timestamp}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
