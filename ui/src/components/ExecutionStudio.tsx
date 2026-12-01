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
    <aside className="h-full w-full flex flex-col min-h-0 bg-white dark:bg-[#0c110f] border-l border-slate-200 dark:border-white/8">
      {/* Tabs */}
      <div className="shrink-0 h-[52px] px-3 border-b border-slate-200 dark:border-white/8 flex items-center gap-3">
        <div className="flex items-center gap-1.5 min-w-0 shrink-0 max-w-[34%]" title={challenge.targetUrl || challenge.name}>
          <span className={`w-2 h-2 rounded-full shrink-0 ${isBusy || isFetching ? 'bg-amber-500 animate-pulse' : 'bg-emerald-500'}`} />
          <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400 truncate">
            {isBusy ? 'Working…' : isFetching ? 'Fetching…' : challenge.targetUrl || challenge.name}
          </span>
        </div>
        <div role="tablist" aria-label="Tools" className="ml-auto h-full flex items-stretch gap-0.5 overflow-x-auto">
          {(
            [
              ['investigate', 'Investigate'],
              ['web', 'Web'],
              ['terminal', 'Runs'],
              ['shell', 'Terminal'],
              ['graphs', 'Graphs'],
              ['flags', challenge.flags.length ? `Flags ${challenge.flags.length}` : 'Flags'],
            ] as const
          ).map(([tab, label]) => (
            <button
              key={tab}
              type="button"
              role="tab"
              aria-selected={activeTab === tab}
              onClick={() => onSwitchTab(tab)}
              className={`relative px-2.5 text-[12.5px] font-medium whitespace-nowrap transition ${
                activeTab === tab
                  ? 'text-slate-900 dark:text-slate-100'
                  : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'
              }`}
            >
              {label}
              {activeTab === tab && <span className="absolute left-2 right-2 bottom-0 h-0.5 rounded-full bg-emerald-500" />}
            </button>
          ))}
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
