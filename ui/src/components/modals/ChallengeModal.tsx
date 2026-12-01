import { X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { CATEGORIES, type Challenge, type ChallengeCategory } from '../../types';

interface ChallengeModalProps {
  open: boolean;
  editMode: boolean;
  activeChallenge: Challenge;
  onClose: () => void;
  onSave: (payload: {
    name: string;
    category: ChallengeCategory;
    targetUrl: string;
    statement: string;
    extra: Record<string, string>;
  }) => Promise<boolean>;
}

export function ChallengeModal({
  open,
  editMode,
  activeChallenge,
  onClose,
  onSave,
}: ChallengeModalProps) {
  const [name, setName] = useState('');
  const [category, setCategory] = useState<ChallengeCategory>('web');
  const [targetUrl, setTargetUrl] = useState('');
  const [statement, setStatement] = useState('');
  const [extra, setExtra] = useState<Record<string, string>>({});
  const setField = (key: string, value: string) => setExtra((e) => ({ ...e, [key]: value }));

  useEffect(() => {
    if (!open) return;
    const from = editMode ? activeChallenge : undefined;
    setExtra({
      kind: from?.kind ?? 'ctf',
      flagFormat: from?.flagFormat ?? '',
      scope: from?.scope ?? '',
      authorisedBy: from?.authorisedBy ?? '',
      authorisedUntil: from?.authorisedUntil ?? '',
    });
    if (editMode) {
      setName(activeChallenge.name);
      setCategory(activeChallenge.category);
      setTargetUrl(activeChallenge.targetUrl);
      setStatement(activeChallenge.statement);
    } else {
      setName('');
      setCategory('web');
      setTargetUrl('');
      setStatement('');
    }
    // Only when the dialog opens: later updates must not overwrite typing.
  }, [open, editMode]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-xs flex items-center justify-center p-4">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim()) return;
          onSave({
            name: name.trim(),
            category,
            targetUrl: targetUrl.trim(),
            statement: statement.trim(),
            extra,
          }).then((ok) => {
            if (ok) onClose();
          });
        }}
        className="w-full max-w-md max-h-full overflow-y-auto rounded-2xl smoked-glass-heavy border border-slate-200 dark:border-emerald-500/35 overflow-hidden"
      >
        <div className="px-5 py-3.5 bg-slate-50 dark:bg-emerald-950/40 border-b border-slate-200 dark:border-emerald-500/20 flex items-center justify-between">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-emerald-50">
            {editMode ? 'Edit Challenge' : 'New Challenge'}
          </h3>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="text-slate-500 dark:text-emerald-300/75 hover:text-slate-900 dark:hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-emerald-300/80 mb-1">
              Name
            </label>
            <input
              type="text"
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Obsidian_Vault_v3"
              className="w-full h-9 px-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-emerald-300/80 mb-1">
              Category
            </label>
            <select
              value={category}
              onChange={(e) => setCategory(e.target.value as ChallengeCategory)}
              className="w-full h-9 px-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
            >
              {CATEGORIES.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-emerald-300/80 mb-1">
              Target URL
            </label>
            <input
              type="text"
              value={targetUrl}
              onChange={(e) => setTargetUrl(e.target.value)}
              placeholder="https://... (optional)"
              className="w-full h-9 px-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 font-mono text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-emerald-300/80 mb-1">
              Challenge Statement
            </label>
            <textarea
              rows={3}
              value={statement}
              onChange={(e) => setStatement(e.target.value)}
              placeholder="Scope, endpoints, artifact hints, and expected flag format..."
              className="w-full p-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 text-xs text-slate-900 dark:text-emerald-50 focus:outline-none focus:border-emerald-500"
            />
          </div>
        </div>

        <div className="px-5 pb-4 space-y-2 text-xs text-slate-700 dark:text-emerald-300/80">
          <div className="flex gap-2">
            <label className="flex-1">
              Kind of work
              <select value={extra.kind ?? 'ctf'} onChange={(e) => setField('kind', e.target.value)} className="w-full h-9 px-2 mt-1 rounded-xl bg-slate-50 dark:bg-[#030504] border border-emerald-500/25">
                <option value="ctf">CTF or lab</option>
                <option value="engagement">Authorised penetration test</option>
              </select>
            </label>
            <label className="flex-1">
              Flag format (if any)
              <input value={extra.flagFormat ?? ''} onChange={(e) => setField('flagFormat', e.target.value)} placeholder="e.g. PZ{...}" className="w-full h-9 px-3 mt-1 rounded-xl bg-slate-50 dark:bg-[#030504] border border-emerald-500/25 font-mono" />
            </label>
          </div>
          <label className="block">
            In scope: hosts, addresses, networks (one per line)
            <textarea rows={2} value={extra.scope ?? ''} onChange={(e) => setField('scope', e.target.value)} placeholder={'10.10.0.0/16\n*.lab.example'} className="w-full p-2 mt-1 rounded-xl bg-slate-50 dark:bg-[#030504] border border-emerald-500/25 font-mono" />
          </label>
          {extra.kind === 'engagement' && (
            <div className="flex gap-2">
              <label className="flex-1">
                Authorised by
                <input value={extra.authorisedBy ?? ''} onChange={(e) => setField('authorisedBy', e.target.value)} className="w-full h-9 px-3 mt-1 rounded-xl bg-slate-50 dark:bg-[#030504] border border-emerald-500/25" />
              </label>
              <label>
                Valid until
                <input type="date" value={extra.authorisedUntil ?? ''} onChange={(e) => setField('authorisedUntil', e.target.value)} className="w-full h-9 px-2 mt-1 rounded-xl bg-slate-50 dark:bg-[#030504] border border-emerald-500/25" />
              </label>
            </div>
          )}
        </div>

        <div className="px-5 py-3 bg-slate-50 dark:bg-emerald-950/30 border-t border-slate-200 dark:border-emerald-500/20 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="h-8 px-3.5 rounded-lg bg-white dark:bg-black/60 border border-slate-300 dark:border-emerald-500/25 text-xs text-slate-700 dark:text-emerald-300/80"
          >
            Cancel
          </button>
          <button
            type="submit"
            className="h-8 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 dark:bg-emerald-500 dark:hover:bg-emerald-400 text-white dark:text-slate-950 text-xs font-semibold transition"
          >
            Save
          </button>
        </div>
      </form>
    </div>
  );
}
