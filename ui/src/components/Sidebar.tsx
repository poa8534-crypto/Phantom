import { Camera, Moon, PanelLeftClose, Plus, Sun, Wrench } from 'lucide-react';
import type { Challenge, ThemeMode } from '../types';

interface SidebarProps {
  challenges: Challenge[];
  activeChallengeId: string;
  theme: ThemeMode;
  connected: boolean;
  width: number;
  onSelectChallenge: (id: string) => void;
  onOpenNewChallenge: () => void;
  onOpenScreenCapture: () => void;
  onOpenBench: () => void;
  onOpenBackendStatus: () => void;
  onToggleTheme: () => void;
  onClose: () => void;
}

/** Challenges on the left, like the session list of a chat app. */
export function Sidebar({
  challenges,
  activeChallengeId,
  theme,
  connected,
  width,
  onSelectChallenge,
  onOpenNewChallenge,
  onOpenScreenCapture,
  onOpenBench,
  onOpenBackendStatus,
  onToggleTheme,
  onClose,
}: SidebarProps) {
  const foot =
    'h-8 flex-1 rounded-lg flex items-center justify-center gap-1.5 text-[11.5px] text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-white/8 transition';
  return (
    <nav
      aria-label="Challenges"
      style={{ width }}
      className="shrink-0 h-full flex flex-col select-none bg-slate-100 dark:bg-[#080b0a] border-r border-slate-200 dark:border-white/8"
    >
      <div className="h-[52px] shrink-0 px-3.5 flex items-center justify-between">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-7 h-7 rounded-lg bg-emerald-500/15 border border-emerald-500/40 text-emerald-600 dark:text-emerald-300 flex items-center justify-center font-mono text-[10.5px] font-bold">
            CD
          </div>
          <span className="text-[13.5px] font-semibold text-slate-900 dark:text-slate-100 truncate">CTFDeck</span>
        </div>
        <button
          type="button"
          onClick={onClose}
          title="Hide sidebar"
          aria-label="Hide sidebar"
          className="w-7 h-7 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 transition"
        >
          <PanelLeftClose className="w-4 h-4" />
        </button>
      </div>

      <div className="px-3 pb-2">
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
      <div className="flex-1 min-h-0 overflow-y-auto px-2 pb-2 space-y-0.5">
        {challenges.map((c) => {
          const active = c.id === activeChallengeId;
          return (
            <button
              key={c.id}
              type="button"
              onClick={() => onSelectChallenge(c.id)}
              aria-current={active ? 'true' : undefined}
              className={`w-full text-left rounded-lg px-2.5 py-2 flex items-start gap-2.5 transition border ${
                active
                  ? 'bg-white dark:bg-white/7 border-slate-200 dark:border-white/10'
                  : 'border-transparent hover:bg-slate-200/60 dark:hover:bg-white/5'
              }`}
            >
              <span
                className={`mt-1.5 w-1.5 h-1.5 rounded-full shrink-0 ${
                  active ? 'bg-emerald-500' : c.flags.length ? 'bg-amber-500' : 'bg-slate-400 dark:bg-slate-600'
                }`}
              />
              <span className="min-w-0">
                <span className="block text-[12.5px] font-medium text-slate-900 dark:text-slate-100 truncate">
                  {c.name}
                </span>
                <span className="block text-[10.5px] font-mono text-slate-500 truncate">
                  {c.category}
                  {c.flags.length ? ` · ${c.flags.length} flag${c.flags.length > 1 ? 's' : ''}` : ''}
                </span>
              </span>
            </button>
          );
        })}
      </div>

      <div className="shrink-0 p-2 border-t border-slate-200 dark:border-white/8 space-y-1">
        <div className="flex gap-1">
          <button type="button" onClick={onOpenScreenCapture} className={foot} title="Capture the screen">
            <Camera className="w-3.5 h-3.5" /> Capture
          </button>
          <button type="button" onClick={onOpenBench} className={foot} title="Open the tool bench">
            <Wrench className="w-3.5 h-3.5" /> Bench
          </button>
        </div>
        <div className="flex gap-1">
          <button type="button" onClick={onOpenBackendStatus} className={foot} title="Backend status">
            <span className={`w-2 h-2 rounded-full ${connected ? 'bg-emerald-500' : 'bg-red-500'}`} />
            {connected ? 'Backend' : 'Offline'}
          </button>
          <button type="button" onClick={onToggleTheme} className={foot} title="Switch dark and light">
            {theme === 'dark' ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
            {theme === 'dark' ? 'Light' : 'Dark'}
          </button>
        </div>
      </div>
    </nav>
  );
}
