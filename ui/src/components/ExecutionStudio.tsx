import { Maximize2, Minimize2, PanelRightClose, Plus, X } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { browser } from '../browser/client';
import type { AgentModelId, Challenge, StudioTab, ThemeMode } from '../types';
import { useDismiss } from '../useDismiss';
import { BrowserPane, type OpenRequest } from './studio/BrowserPane';
import { ErrorBoundary } from './ErrorBoundary';
import { FlagsNotesTab } from './studio/FlagsNotesTab';
import { GraphsMapTab } from './studio/GraphsMapTab';
import { InvestigationTab } from './studio/InvestigationTab';
import { LiveTerminalTab } from './studio/LiveTerminalTab';
import { LiveWebPreviewTab } from './studio/LiveWebPreviewTab';
import { PANES } from './studio/panes';
import { RequestLab } from './studio/RequestLab';
import { ShellTab } from './studio/ShellTab';

interface ExecutionStudioProps {
  challenge: Challenge;
  activeTab: StudioTab;
  theme: ThemeMode;
  modelId: AgentModelId;
  isBusy: boolean;
  isFetching: boolean;
  scanPulseKey: number;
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

const STORE = 'ctfdeck.tabs';

function savedTabs(): StudioTab[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORE) ?? 'null');
    if (Array.isArray(saved)) {
      const known = PANES.map((p) => p.id).filter((id) => saved.includes(id));
      if (known.length) return saved.filter((id, i) => known.includes(id) && saved.indexOf(id) === i);
    }
  } catch {
    /* storage unavailable or damaged */
  }
  return ['investigate', 'browser'];
}

/** The right side: tabs you open and close, like the panes of a coding agent. */
export function ExecutionStudio(props: ExecutionStudioProps) {
  const { challenge, activeTab, onSwitchTab } = props;
  const [saved, setSaved] = useState(savedTabs);
  const tabs = saved.includes(activeTab) ? saved : [...saved, activeTab];
  const [menu, setMenu] = useState(false);
  const menuRef = useDismiss<HTMLDivElement>(menu, () => setMenu(false));
  // A pane is built when first looked at, then kept, so what you typed and what it shows stay.
  const seen = useRef(new Set<StudioTab>());
  seen.current.add(activeTab);

  useEffect(() => {
    if (!saved.includes(activeTab)) setSaved(tabs);
  }, [activeTab]);
  useEffect(() => {
    try {
      localStorage.setItem(STORE, JSON.stringify(saved));
    } catch {
      /* storage unavailable */
    }
  }, [saved]);

  const close = (id: StudioTab) => {
    const left = tabs.filter((t) => t !== id);
    seen.current.delete(id);
    setSaved(left);
    if (id === 'browser') browser.close().catch((e) => props.onToast(String(e)));
    if (left.length === 0) {
      onSwitchTab('investigate');
      props.onClose();
    } else if (id === activeTab) {
      onSwitchTab(left[Math.min(tabs.indexOf(id), left.length - 1)]);
    }
  };

  const render = (id: StudioTab): ReactNode => {
    switch (id) {
      case 'browser':
        return <BrowserPane challenge={challenge} request={props.browserRequest} onToast={props.onToast} />;
      case 'investigate':
        return <InvestigationTab challenge={challenge} busy={props.isBusy || props.running} onWork={props.onWork} onToast={props.onToast} />;
      case 'requests':
        return <RequestLab challenge={challenge} onUpdate={props.onUpdate} onToast={props.onToast} />;
      case 'page':
        return <LiveWebPreviewTab challenge={challenge} isFetching={props.isFetching} scanPulseKey={props.scanPulseKey} onFetchUrl={props.onFetchUrl} />;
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

  return (
    <aside className="h-full w-full flex flex-col min-h-0 bg-white dark:bg-[#0c110f] border-l border-slate-200 dark:border-white/8">
      <div className="shrink-0 h-[44px] px-2 border-b border-slate-200 dark:border-white/8 flex items-center gap-1">
        <div role="tablist" aria-label="Tools" className="min-w-0 flex items-center gap-1 overflow-x-auto [scrollbar-width:none]">
          {tabs.map((id) => {
            const pane = PANES.find((p) => p.id === id)!;
            const active = id === activeTab;
            const count = id === 'flags' && challenge.flags.length ? ` ${challenge.flags.length}` : '';
            return (
              <div
                key={id}
                ref={active ? (el) => el?.scrollIntoView({ block: 'nearest', inline: 'nearest' }) : undefined}
                onAuxClick={(e) => e.button === 1 && close(id)}
                className={`group shrink-0 h-7 flex items-center rounded-md text-[12px] ${
                  active
                    ? 'bg-slate-200/80 dark:bg-white/10 text-slate-900 dark:text-slate-100'
                    : 'text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-white/5'
                }`}
              >
                <button type="button" role="tab" aria-selected={active} onClick={() => onSwitchTab(id)} className="h-full pl-2 pr-1 flex items-center gap-1.5 whitespace-nowrap">
                  <pane.icon className="w-3.5 h-3.5" />
                  {pane.label}
                  {count}
                </button>
                <button
                  type="button"
                  onClick={() => close(id)}
                  aria-label={`Close ${pane.label}`}
                  title="Close tab"
                  className={`mr-1 h-4 w-4 rounded flex items-center justify-center hover:bg-slate-300/80 dark:hover:bg-white/15 ${active ? '' : 'invisible group-hover:visible'}`}
                >
                  <X className="w-3 h-3" />
                </button>
              </div>
            );
          })}
        </div>

        <div ref={menuRef} className="relative shrink-0">
          <button type="button" className={icon} onClick={() => setMenu((v) => !v)} aria-label="Open a tab" aria-expanded={menu} title="Open a tab">
            <Plus className="w-4 h-4" />
          </button>
          {menu && (
            <div data-covers role="menu" className="fixed z-50 mt-1 w-60 -translate-x-1/2 rounded-xl border border-slate-200 dark:border-white/12 bg-white dark:bg-[#161d1a] shadow-xl p-1.5" style={{ left: Math.max(130, Math.min(window.innerWidth - 130, (menuRef.current?.getBoundingClientRect().left ?? 0) + 14)) }}>
              {PANES.map((pane) => (
                <button
                  key={pane.id}
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenu(false);
                    onSwitchTab(pane.id);
                  }}
                  className="w-full h-8 px-2.5 rounded-lg flex items-center gap-2.5 text-[12.5px] text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-white/8"
                >
                  <pane.icon className="w-3.5 h-3.5 text-slate-500" />
                  <span className="flex-1 text-left">{pane.label}</span>
                  {pane.keys && <span className="font-mono text-[10px] text-slate-400">{pane.keys}</span>}
                </button>
              ))}
            </div>
          )}
        </div>

        <span
          title={busy ? 'Working' : challenge.targetUrl || challenge.name}
          className={`ml-auto w-2 h-2 mx-1 rounded-full shrink-0 ${busy ? 'bg-amber-500 animate-pulse' : 'bg-emerald-500'}`}
        />
        <button type="button" className={icon} onClick={props.onToggleMaximized} aria-label={props.maximized ? 'Restore the panel' : 'Expand the panel'} title={props.maximized ? 'Restore' : 'Expand'}>
          {props.maximized ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
        </button>
        <button type="button" className={icon} onClick={props.onClose} aria-label="Close the panel" title="Close the panel">
          <PanelRightClose className="w-3.5 h-3.5" />
        </button>
      </div>

      {tabs.map((id) =>
        seen.current.has(id) ? (
          <div key={`${challenge.id}:${id}`} role="tabpanel" className={id === activeTab ? 'flex-1 min-h-0 flex flex-col' : 'hidden'}>
            <ErrorBoundary inline label={id}>{render(id)}</ErrorBoundary>
          </div>
        ) : null,
      )}
    </aside>
  );
}
