import { Archive, Plus, Settings, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { Challenge } from '../types';
import { flagsToShow } from './barStatus';

interface SidebarProps {
  challenges: Challenge[];
  activeChallengeId: string;
  /** The chat that is being worked on right now (the model is answering, a tool runs ...). */
  busyChallengeId?: string | null;
  width: number;
  onSelectChallenge: (id: string) => void;
  onArchive: (id: string) => void;
  onDelete: (id: string) => void;
  onOpenNewChallenge: () => void;
  onOpenSettings: () => void;
}

/** Challenges on the left, like the session list of a chat app. */
export function Sidebar({
  challenges,
  activeChallengeId,
  busyChallengeId,
  width,
  onSelectChallenge,
  onArchive,
  onDelete,
  onOpenNewChallenge,
  onOpenSettings,
}: SidebarProps) {
  // Deleting asks twice: the first click arms it, the second does it.
  const [armed, setArmed] = useState<string | null>(null);
  return (
    <nav
      aria-label="Challenges"
      style={{ width }}
      className="shrink-0 h-full flex flex-col select-none bg-slate-100 dark:bg-[#080b0a] border-r border-slate-200 dark:border-white/8"
    >
      <div className="px-3 pt-3 pb-2">
        <button
          type="button"
          onClick={onOpenNewChallenge}
          className="w-full h-9 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[12.5px] font-medium text-slate-700 dark:text-slate-200 flex items-center justify-center gap-2 transition"
        >
          <Plus className="w-4 h-4" />
          New challenge
        </button>
      </div>

      <div className="px-4 pt-2 pb-1 text-[10.5px] font-mono font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-500">
        Challenges
      </div>
      <div className="flex-1 min-h-0 overflow-y-auto px-3 pb-2 space-y-1.5">
        {challenges.map((c) => {
          const active = c.id === activeChallengeId;
          const working = c.id === busyChallengeId;
          // As in the right bar: ones you rejected do not count.
          const flags = flagsToShow(c.flags).shown.length;
          return (
            <div key={c.id} className="group relative" onMouseLeave={() => setArmed((a) => (a === c.id ? null : a))}>
            <button
              type="button"
              onClick={() => onSelectChallenge(c.id)}
              aria-current={active ? 'true' : undefined}
              aria-busy={working || undefined}
              className={`w-full text-left rounded-xl pl-3 pr-3 group-hover:pr-16 group-focus-within:pr-16 py-1.5 flex items-center gap-2.5 transition-colors border ${
                working
                  ? 'bg-emerald-500/10 border-emerald-500/70 ring-1 ring-emerald-500/40 shadow-[0_0_14px_rgba(16,185,129,0.25)]'
                  : active
                  ? 'bg-white dark:bg-white/10 border-slate-300 dark:border-white/20'
                  : 'border-slate-200 dark:border-white/10 hover:bg-slate-200/60 dark:hover:bg-white/5'
              }`}
            >
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  working ? 'bg-emerald-500 animate-pulse' : active ? 'bg-emerald-500' : flags ? 'bg-amber-500' : 'bg-slate-400 dark:bg-slate-600'
                }`}
              />
              <span className="min-w-0">
                <span className="block text-[12.5px] font-medium text-slate-900 dark:text-slate-100 truncate">
                  {c.name}
                </span>
                <span className="block text-[10.5px] font-mono text-slate-500 truncate">
                  {c.category}
                  {flags ? ` · ${flags} flag${flags > 1 ? 's' : ''}` : ''}
                  {working ? ' · working' : ''}
                </span>
              </span>
            </button>
            <div className="absolute right-1.5 top-1/2 -translate-y-1/2 flex items-center gap-0.5 opacity-0 pointer-events-none group-hover:opacity-100 group-hover:pointer-events-auto focus-within:opacity-100 focus-within:pointer-events-auto">
              {armed === c.id ? (
                <button type="button" onClick={() => { setArmed(null); onDelete(c.id); }} className="h-6 px-2 rounded-md bg-red-600 text-white text-[11px]">
                  Delete?
                </button>
              ) : (
                <>
                  <button type="button" title="Archive" aria-label={`Archive ${c.name}`} onClick={() => onArchive(c.id)} className="h-6 w-6 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-300/70 dark:hover:bg-white/15">
                    <Archive className="w-3.5 h-3.5" />
                  </button>
                  <button type="button" title="Delete" aria-label={`Delete ${c.name}`} onClick={() => setArmed(c.id)} className="h-6 w-6 rounded-md flex items-center justify-center text-slate-500 hover:text-red-500 hover:bg-slate-300/70 dark:hover:bg-white/15">
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </>
              )}
            </div>
            </div>
          );
        })}
      </div>

      {/* Room on the left for the security shield. */}
      <div className="shrink-0 h-14 pl-14 pr-3 border-t border-slate-200 dark:border-white/8 flex items-center">
        <button
          type="button"
          onClick={onOpenSettings}
          className="w-full h-9 rounded-lg px-2.5 flex items-center gap-2 text-[12.5px] text-slate-700 dark:text-slate-200 hover:bg-slate-200/70 dark:hover:bg-white/8 transition"
        >
          <Settings className="w-4 h-4" />
          Settings
        </button>
      </div>
    </nav>
  );
}
