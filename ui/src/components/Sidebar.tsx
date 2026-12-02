import { Plus } from 'lucide-react';
import type { Challenge, ThemeMode } from '../types';
import { flagsToShow } from './barStatus';

interface SidebarProps {
  challenges: Challenge[];
  activeChallengeId: string;
  theme: ThemeMode;
  width: number;
  onSelectChallenge: (id: string) => void;
  onOpenNewChallenge: () => void;
  onToggleTheme: () => void;
}

/** Challenges on the left, like the session list of a chat app. */
export function Sidebar({
  challenges,
  activeChallengeId,
  theme,
  width,
  onSelectChallenge,
  onOpenNewChallenge,
  onToggleTheme,
}: SidebarProps) {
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
          // As in the right bar: ones you rejected do not count.
          const flags = flagsToShow(c.flags).shown.length;
          return (
            <button
              key={c.id}
              type="button"
              onClick={() => onSelectChallenge(c.id)}
              aria-current={active ? 'true' : undefined}
              className={`w-full text-left rounded-xl px-3 py-1 flex items-center gap-2.5 transition border ${
                active
                  ? 'bg-white dark:bg-white/10 border-slate-300 dark:border-white/20'
                  : 'border-slate-200 dark:border-white/10 hover:bg-slate-200/60 dark:hover:bg-white/5'
              }`}
            >
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  active ? 'bg-emerald-500' : flags ? 'bg-amber-500' : 'bg-slate-400 dark:bg-slate-600'
                }`}
              />
              <span className="min-w-0">
                <span className="block text-[12.5px] font-medium text-slate-900 dark:text-slate-100 truncate">
                  {c.name}
                </span>
                <span className="block text-[10.5px] font-mono text-slate-500 truncate">
                  {c.category}
                  {flags ? ` · ${flags} flag${flags > 1 ? 's' : ''}` : ''}
                </span>
              </span>
            </button>
          );
        })}
      </div>

      {/* Room on the left for the security shield. */}
      <div className="shrink-0 h-14 pl-14 pr-3 border-t border-slate-200 dark:border-white/8 flex items-center justify-between text-[12px] text-slate-600 dark:text-slate-300">
        <span>Dark mode</span>
        <button
          type="button"
          role="switch"
          aria-checked={theme === 'dark'}
          aria-label="Dark mode"
          onClick={onToggleTheme}
          className={`h-5 w-9 rounded-full p-0.5 transition ${theme === 'dark' ? 'bg-emerald-600' : 'bg-slate-400'}`}
        >
          <span className={`block h-4 w-4 rounded-full bg-white transition-transform ${theme === 'dark' ? 'translate-x-4' : ''}`} />
        </button>
      </div>
    </nav>
  );
}
