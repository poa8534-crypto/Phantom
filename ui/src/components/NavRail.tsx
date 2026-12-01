import {
  Camera,
  Flag,
  Globe,
  LineChart,
  Plus,
  Search,
  Terminal,
  Wrench,
} from 'lucide-react';
import type { Challenge, StudioTab } from '../types';

interface NavRailProps {
  challenges: Challenge[];
  activeChallengeId: string;
  activeTab: StudioTab;
  flagCount: number;
  sseConnected: boolean;
  onSelectChallenge: (id: string) => void;
  onOpenNewChallenge: () => void;
  onSwitchTab: (tab: StudioTab) => void;
  onOpenScreenCapture: () => void;
  onOpenBackendStatus: () => void;
  onOpenBench: () => void;
}

export function NavRail({
  challenges,
  activeChallengeId,
  activeTab,
  flagCount,
  sseConnected,
  onSelectChallenge,
  onOpenNewChallenge,
  onSwitchTab,
  onOpenScreenCapture,
  onOpenBackendStatus,
  onOpenBench,
}: NavRailProps) {
  return (
    <nav
      aria-label="Primary Workspace Navigation"
      className="relative w-[56px] shrink-0 h-full smoked-glass border-r border-slate-200 dark:border-emerald-500/20 flex flex-col items-center justify-between py-3.5 z-30 select-none"
    >
      <div className="flex flex-col items-center gap-2.5">
        {/* Monogram */}
        <div
          className="w-9 h-9 rounded-xl bg-emerald-50 dark:bg-emerald-950/90 border border-emerald-500/40 dark:border-emerald-500/50 text-emerald-700 dark:text-emerald-300 flex items-center justify-center font-mono text-xs font-bold tracking-tighter shadow-toxic-glow"
          title="CTFDeck"
        >
          CD
        </div>

        <div className="w-5 h-px bg-slate-200 dark:bg-emerald-500/20 my-0.5" />

        {/* Active Challenge Switcher Icons */}
        <div className="flex flex-col items-center gap-2 max-h-[168px] overflow-y-auto py-0.5">
          {challenges.map((ch) => {
            const active = ch.id === activeChallengeId;
            return (
              <button
                key={ch.id}
                type="button"
                onClick={() => onSelectChallenge(ch.id)}
                title={`${ch.name} · ${ch.category}`}
                className={`w-9 h-9 rounded-xl font-mono text-[11px] font-bold flex items-center justify-center transition ${
                  active
                    ? 'bg-emerald-600 dark:bg-emerald-500 text-white dark:text-slate-950 shadow-toxic-glow'
                    : 'bg-slate-100 dark:bg-emerald-950/60 hover:bg-emerald-50 dark:hover:bg-emerald-900/60 text-slate-700 dark:text-emerald-300/80 border border-slate-200 dark:border-emerald-500/25'
                }`}
              >
                {ch.shortCode}
              </button>
            );
          })}
        </div>

        {/* Create Challenge Button */}
        <button
          type="button"
          onClick={onOpenNewChallenge}
          title="New challenge"
          className="w-9 h-9 rounded-xl border border-dashed border-slate-300 dark:border-emerald-500/35 hover:border-emerald-500 hover:bg-emerald-50 dark:hover:bg-emerald-950/60 text-slate-500 dark:text-emerald-400/75 hover:text-emerald-700 dark:hover:text-emerald-300 flex items-center justify-center transition"
        >
          <Plus className="w-4 h-4" />
        </button>

        <div className="w-5 h-px bg-slate-200 dark:bg-emerald-500/20 my-0.5" />

        {/* Quick Tab Shortcuts */}
        <button
          type="button"
          onClick={() => onSwitchTab('investigate')}
          title="Investigation board"
          className={`w-9 h-9 rounded-xl flex items-center justify-center border ${
            activeTab === 'investigate'
              ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
              : 'border-transparent text-slate-500 dark:text-emerald-400/70'
          }`}
        >
          <Search className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={() => onSwitchTab('web')}
          title="Web page"
          className={`w-9 h-9 rounded-xl flex items-center justify-center transition border ${
            activeTab === 'web'
              ? 'bg-emerald-50 dark:bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
              : 'border-transparent text-slate-500 dark:text-emerald-400/70 hover:text-emerald-700 dark:hover:text-emerald-300 hover:bg-slate-100 dark:hover:bg-emerald-950/60'
          }`}
        >
          <Globe className="w-4 h-4" />
        </button>

        <button
          type="button"
          onClick={() => onSwitchTab('terminal')}
          title="Terminal"
          className={`w-9 h-9 rounded-xl flex items-center justify-center transition border ${
            activeTab === 'terminal'
              ? 'bg-emerald-50 dark:bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
              : 'border-transparent text-slate-500 dark:text-emerald-400/70 hover:text-emerald-700 dark:hover:text-emerald-300 hover:bg-slate-100 dark:hover:bg-emerald-950/60'
          }`}
        >
          <Terminal className="w-4 h-4" />
        </button>

        <button
          type="button"
          onClick={() => onSwitchTab('graphs')}
          title="Graphs & Attack Map"
          className={`w-9 h-9 rounded-xl flex items-center justify-center transition border ${
            activeTab === 'graphs'
              ? 'bg-emerald-50 dark:bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
              : 'border-transparent text-slate-500 dark:text-emerald-400/70 hover:text-emerald-700 dark:hover:text-emerald-300 hover:bg-slate-100 dark:hover:bg-emerald-950/60'
          }`}
        >
          <LineChart className="w-4 h-4" />
        </button>

        <button
          type="button"
          onClick={onOpenScreenCapture}
          title="Screen Capture Window Picker"
          className="w-9 h-9 rounded-xl border border-transparent text-slate-500 dark:text-emerald-400/70 hover:text-emerald-700 dark:hover:text-emerald-300 hover:bg-slate-100 dark:hover:bg-emerald-950/60 flex items-center justify-center transition"
        >
          <Camera className="w-4 h-4" />
        </button>
      </div>

      {/* Bottom Controls */}
      <div className="flex flex-col items-center gap-2.5">
        <button
          type="button"
          onClick={onOpenBench}
          title="Tool bench: every tool the agent can choose from"
          className="w-9 h-9 rounded-xl border border-transparent text-slate-500 dark:text-emerald-400/70 hover:text-emerald-700 dark:hover:text-emerald-300 hover:bg-slate-100 dark:hover:bg-emerald-950/60 flex items-center justify-center transition"
        >
          <Wrench className="w-4 h-4" />
        </button>

        {/* Flags Vault Badge */}
        <button
          type="button"
          onClick={() => onSwitchTab('flags')}
          title="Flags Vault & Investigation Notes"
          className={`relative w-9 h-9 rounded-xl border flex items-center justify-center transition ${
            activeTab === 'flags'
              ? 'bg-emerald-50 dark:bg-emerald-900/70 border-emerald-500/50 text-emerald-700 dark:text-emerald-300'
              : 'bg-slate-100 dark:bg-emerald-950/80 hover:bg-emerald-50 dark:hover:bg-emerald-900/70 border-slate-200 dark:border-emerald-500/25 text-emerald-700 dark:text-emerald-300'
          }`}
        >
          <Flag className="w-4 h-4" />
          <span className="absolute -top-1.5 -right-1.5 min-w-[18px] h-[18px] px-1 rounded-full bg-red-600 text-white font-mono text-[10px] font-bold flex items-center justify-center tabular-nums">
            {flagCount}
          </span>
        </button>

        {/* Live Engine Status Pill */}
        <button
          type="button"
          onClick={onOpenBackendStatus}
          title="Models and tools status"
          className="w-9 py-2 rounded-xl bg-emerald-50 dark:bg-emerald-950/80 hover:bg-emerald-100 dark:hover:bg-emerald-900/70 border border-emerald-200 dark:border-emerald-500/25 flex flex-col items-center gap-1 transition"
        >
          <span
            className={`w-2 h-2 rounded-full ${
              sseConnected ? 'bg-emerald-500 pulse-dot' : 'bg-amber-500'
            }`}
          />
          <span className="font-mono text-[9px] font-semibold tracking-tighter text-emerald-700 dark:text-emerald-300 uppercase">
            {sseConnected ? 'ON' : '...'}
          </span>
        </button>
      </div>
    </nav>
  );
}
