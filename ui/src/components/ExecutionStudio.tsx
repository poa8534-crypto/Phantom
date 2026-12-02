import { Maximize2, Minimize2, PanelRightClose } from 'lucide-react';
import { useRef, type ReactNode } from 'react';
import type { AgentModelId, Challenge, StudioTab, ThemeMode } from '../types';
import { BrowserPane, type OpenRequest } from './studio/BrowserPane';
import { ErrorBoundary } from './ErrorBoundary';
import { FlagsNotesTab } from './studio/FlagsNotesTab';
import { GraphsMapTab } from './studio/GraphsMapTab';
import { InvestigationTab } from './studio/InvestigationTab';
import { LiveTerminalTab } from './studio/LiveTerminalTab';
import { TOOLS, toolOf } from './studio/panes';
import { RequestLab } from './studio/RequestLab';
import { ShellTab } from './studio/ShellTab';

interface ExecutionStudioProps {
  challenge: Challenge;
  activeTab: StudioTab;
  theme: ThemeMode;
  modelId: AgentModelId;
  isBusy: boolean;
  isFetching: boolean;
  maximized: boolean;
  browserRequest: OpenRequest | null;
  onToggleMaximized: () => void;
  onClose: () => void;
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

/** The right side: five tools to look at and touch the target. */
export function ExecutionStudio(props: ExecutionStudioProps) {
  const { challenge, activeTab, onSwitchTab } = props;
  const tool = toolOf(activeTab);
  // A view is built when first looked at, then kept, so what you typed and what it shows stay.
  const seen = useRef(new Set<StudioTab>());
  seen.current.add(activeTab);
  // Coming back to a tool returns to the view you left.
  const last = useRef<Partial<Record<string, StudioTab>>>({});
  last.current[tool.id] = activeTab;

  const render = (id: StudioTab): ReactNode => {
    switch (id) {
      case 'browser':
        return (
          <BrowserPane
            challenge={challenge}
            request={props.browserRequest}
            onToast={props.onToast}
            fetching={props.isFetching}
            onInspect={props.onFetchUrl}
          />
        );
      case 'investigate':
        return <InvestigationTab challenge={challenge} busy={props.isBusy || props.running} onWork={props.onWork} onToast={props.onToast} />;
      case 'requests':
        return <RequestLab challenge={challenge} onUpdate={props.onUpdate} onToast={props.onToast} />;
      case 'shell':
        return <ShellTab challenge={challenge} onToast={props.onToast} />;
      case 'terminal':
        return (
          <LiveTerminalTab
            challenge={challenge}
            modelId={props.modelId}
            isBusy={props.isBusy}
            onTriage={props.onTriage}
            live={props.live}
            running={props.running}
            onRun={props.onRun}
            onStop={props.onStop}
          />
        );
      case 'graphs':
        return <GraphsMapTab challenge={challenge} theme={props.theme} />;
      case 'flags':
        return (
          <FlagsNotesTab
            challenge={challenge}
            onSaveNotes={props.onSaveNotes}
            onAddFlag={props.onAddFlag}
            onDecodeCipher={props.onDecodeCipher}
            onCopyText={props.onCopyText}
            onFlagState={props.onFlagState}
          />
        );
    }
  };

  const icon = 'h-7 w-7 shrink-0 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8';
  const busy = props.isBusy || props.running || props.isFetching;
  const views = TOOLS.flatMap((t) => t.views.map((v) => v.id));

  return (
    <aside className="@container h-full w-full flex flex-col min-h-0 bg-white dark:bg-[#0c110f] border-l border-slate-200 dark:border-white/8">
      <div className="shrink-0 h-[52px] pl-1 pr-2 border-b border-slate-200 dark:border-white/8 flex items-center">
        <div role="tablist" aria-label="Tools" className="min-w-0 h-full flex items-stretch">
          {TOOLS.map((t) => {
            const active = t.id === tool.id;
            return (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => onSwitchTab(last.current[t.id] ?? t.views[0].id)}
                className={`relative px-1.5 @md:px-3.5 text-[12.5px] font-medium whitespace-nowrap transition ${
                  active
                    ? 'text-emerald-700 dark:text-emerald-300'
                    : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-100'
                }`}
              >
                {t.label}
                {active && <span className="absolute left-1 right-1 bottom-0 h-0.5 rounded-full bg-emerald-500" />}
              </button>
            );
          })}
        </div>

        <span
          title={busy ? 'Working' : challenge.targetUrl || challenge.name}
          className={`ml-auto w-2 h-2 mx-1 rounded-full shrink-0 @max-sm:hidden ${busy ? 'bg-amber-500 animate-pulse' : 'bg-emerald-500'}`}
        />
        <button type="button" className={`${icon} @max-sm:ml-auto`} onClick={props.onToggleMaximized} aria-label={props.maximized ? 'Restore the panel' : 'Expand the panel'} title={props.maximized ? 'Restore' : 'Expand'}>
          {props.maximized ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
        </button>
        <button type="button" className={icon} onClick={props.onClose} aria-label="Close the panel" title="Close the panel">
          <PanelRightClose className="w-3.5 h-3.5" />
        </button>
      </div>

      {tool.views.length > 1 && (
        <div role="tablist" aria-label={`${tool.label} views`} className="shrink-0 h-9 px-2 border-b border-slate-200 dark:border-white/8 flex items-center gap-1">
          {tool.views.map((v) => (
            <button
              key={v.id}
              type="button"
              role="tab"
              aria-selected={v.id === activeTab}
              onClick={() => onSwitchTab(v.id)}
              className={`h-6 px-2.5 rounded-md text-[12px] transition ${
                v.id === activeTab
                  ? 'bg-slate-200/80 dark:bg-white/10 text-slate-900 dark:text-slate-100'
                  : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-100'
              }`}
            >
              {v.label}
            </button>
          ))}
        </div>
      )}

      {views.map((id) =>
        seen.current.has(id) ? (
          <div key={`${challenge.id}:${id}`} role="tabpanel" className={id === activeTab ? 'flex-1 min-h-0 flex flex-col' : 'hidden'}>
            <ErrorBoundary inline label={id}>{render(id)}</ErrorBoundary>
          </div>
        ) : null,
      )}
    </aside>
  );
}
