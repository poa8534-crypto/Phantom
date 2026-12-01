import { Moon, Sun } from 'lucide-react';
import type { AgentModelId, Challenge, StudioTab, ThemeMode } from '../types';
import { FlagsNotesTab } from './studio/FlagsNotesTab';
import { GraphsMapTab } from './studio/GraphsMapTab';
import { LiveTerminalTab } from './studio/LiveTerminalTab';
import { LiveWebPreviewTab } from './studio/LiveWebPreviewTab';
import { InvestigationTab } from './studio/InvestigationTab';
import { RequestLab } from './studio/RequestLab';
import { ShellTab } from './studio/ShellTab';
import { useState } from 'react';

interface ExecutionStudioProps {
  challenge: Challenge;
  activeTab: StudioTab;
  theme: ThemeMode;
  modelId: AgentModelId;
  isBusy: boolean;
  isFetching: boolean;
  scanPulseKey: number;
  onSwitchTab: (tab: StudioTab) => void;
  onToggleTheme: () => void;
  onFetchUrl: (url: string) => void;
  onWork: (action: () => Promise<unknown>, done: string) => Promise<boolean>;
  onUpdate: (challenge: Challenge) => void;
  onToast: (message: string) => void;
  onFlagState: (value: string, state: string) => void;
  live: string;
  running: boolean;
  onTriage: () => void;
  onRun: (line: string) => Promise<boolean>;
  onStop: () => void;
  onSaveNotes: (id: string, notes: string) => Promise<boolean>;
  onAddFlag: (value: string, source: string) => void;
  onDecodeCipher: (payload: string, method: string) => Promise<{ methodUsed: string; decoded: string }>;
  onCopyText: (val: string) => void;
}

export function ExecutionStudio({
  challenge,
  activeTab,
  theme,
  modelId,
  isBusy,
  isFetching,
  scanPulseKey,
  onSwitchTab,
  onToggleTheme,
  onFetchUrl,
  onWork,
  onUpdate,
  onToast,
  onFlagState,
  live,
  running,
  onTriage,
  onRun,
  onStop,
  onSaveNotes,
  onAddFlag,
  onDecodeCipher,
  onCopyText,
}: ExecutionStudioProps) {
  const [webView, setWebView] = useState<'page' | 'requests'>('requests');
  return (
    <aside className="w-full lg:w-[58%] h-1/2 lg:h-full smoked-glass flex flex-col min-h-0">
      {/* Top Activity Strip + Mode Tabs + Light/Dark Toggle */}
      <div className="shrink-0 px-5 py-2.5 border-b border-slate-200 dark:border-emerald-500/20 bg-white/80 dark:bg-black/35 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              isBusy || isFetching
                ? 'bg-amber-500 pulse-dot'
                : 'bg-emerald-500 pulse-dot'
            }`}
          />
          <span className="font-mono text-[11px] font-medium text-emerald-700 dark:text-emerald-300 truncate max-w-[280px]">
            {isBusy
              ? 'ACTIVE · Working...'
              : isFetching
              ? `FETCHING · ${challenge.targetUrl}`
              : challenge.targetUrl || challenge.name}
          </span>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <div className="inline-flex flex-wrap items-center p-0.5 rounded-xl bg-slate-100 dark:bg-black/70 border border-slate-200 dark:border-emerald-500/25">
            {(
              [
                ['investigate', 'Investigate'],
                ['web', 'Web'],
                ['terminal', 'Runs'],
                ['shell', 'Terminal'],
                ['graphs', 'Graphs'],
                ['flags', `Flags (${challenge.flags.length})`],
              ] as const
            ).map(([tab, label]) => (
              <button
                key={tab}
                type="button"
                onClick={() => onSwitchTab(tab)}
                className={`px-2 py-1 rounded-lg text-xs font-medium whitespace-nowrap border ${
                  activeTab === tab
                    ? 'bg-white dark:bg-emerald-950 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
                    : 'border-transparent text-slate-600 dark:text-emerald-300/70'
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          {/* Dark / Light Switch */}
          <button
            type="button"
            onClick={onToggleTheme}
            title="Switch between Dark Shadow Mode and Clean Light Mode"
            className="h-7 px-2.5 rounded-lg bg-white dark:bg-black/75 hover:bg-slate-100 dark:hover:bg-emerald-950/80 border border-slate-200 dark:border-emerald-500/25 text-[11px] font-mono font-medium text-slate-700 dark:text-emerald-300 flex items-center gap-1.5 transition shrink-0 whitespace-nowrap"
          >
            {theme === 'dark' ? (
              <>
                <Sun className="w-3.5 h-3.5" />
                <span>Light</span>
              </>
            ) : (
              <>
                <Moon className="w-3.5 h-3.5" />
                <span>Dark</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* Active Tab Content */}
      {activeTab === 'investigate' && (
        <InvestigationTab challenge={challenge} busy={isBusy || running} onWork={onWork} onToast={onToast} />
      )}
      {activeTab === 'web' && (
        <div className="flex-1 flex flex-col min-h-0">
          <div className="flex gap-2 px-4 pt-2">
            {(['requests', 'page'] as const).map((v) => (
              <button
                key={v}
                type="button"
                onClick={() => setWebView(v)}
                className={`text-xs ${webView === v ? 'text-emerald-600 dark:text-emerald-300 underline' : 'text-slate-500'}`}
              >
                {v === 'requests' ? 'Request lab' : 'Page analysis'}
              </button>
            ))}
          </div>
          {webView === 'requests' ? (
            <RequestLab challenge={challenge} onUpdate={onUpdate} onToast={onToast} />
          ) : (
            <LiveWebPreviewTab challenge={challenge} isFetching={isFetching} scanPulseKey={scanPulseKey} onFetchUrl={onFetchUrl} />
          )}
        </div>
      )}
      {activeTab === 'shell' && <ShellTab challenge={challenge} onToast={onToast} />}
      {activeTab === 'terminal' && (
        <LiveTerminalTab
          challenge={challenge}
          modelId={modelId}
          isBusy={isBusy}
          onTriage={onTriage}
          live={live}
          running={running}
          onRun={onRun}
          onStop={onStop}
        />
      )}
      {activeTab === 'graphs' && (
        <GraphsMapTab challenge={challenge} theme={theme} />
      )}
      {activeTab === 'flags' && (
        <FlagsNotesTab
          challenge={challenge}
          onSaveNotes={onSaveNotes}
          onAddFlag={onAddFlag}
          onDecodeCipher={onDecodeCipher}
          onCopyText={onCopyText}
          onFlagState={onFlagState}
        />
      )}
    </aside>
  );
}
