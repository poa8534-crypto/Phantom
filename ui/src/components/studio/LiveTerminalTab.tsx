import { Play, ShieldCheck, Terminal as TerminalIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { MODELS, type AgentModelId, type Challenge } from '../../types';

interface LiveTerminalTabProps {
  challenge: Challenge;
  modelId: AgentModelId;
  isBusy: boolean;
  onTriage: () => void;
  live: string;
  running: boolean;
  onRun: (line: string) => Promise<boolean>;
  onStop: () => void;
}

export function LiveTerminalTab({
  challenge,
  modelId,
  isBusy,
  onTriage,
  live,
  running,
  onRun,
  onStop,
}: LiveTerminalTabProps) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [line, setLine] = useState('');

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [challenge.terminalLines.length, live]);

  // Output that arrived while the tab was hidden: show the newest when it comes back.
  useEffect(() => {
    const box = scrollRef.current;
    if (!box) return;
    const observer = new ResizeObserver(() => {
      box.scrollTop = box.scrollHeight;
    });
    observer.observe(box);
    return () => observer.disconnect();
  }, []);

  return (
    <div className="flex-1 flex flex-col min-h-0 p-4 pb-14 gap-3 overflow-hidden">
      {/* System & Engine Summary Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 shrink-0">
        <div className="p-3 rounded-xl bg-white dark:bg-[#0f1513] border border-slate-200 dark:border-white/10">
          <div className="text-[10.5px] font-mono text-slate-500 dark:text-slate-500 uppercase">
            Recent Runs
          </div>
          <div className="text-xs font-mono font-semibold text-emerald-700 dark:text-emerald-300 mt-0.5 truncate tabular-nums">
            {challenge.executionHistory.length} recorded
          </div>
        </div>
        <div className="p-3 rounded-xl bg-white dark:bg-[#0f1513] border border-slate-200 dark:border-white/10">
          <div className="text-[10.5px] font-mono text-slate-500 dark:text-slate-500 uppercase">
            Model
          </div>
          <div className="text-xs font-mono font-semibold text-emerald-700 dark:text-emerald-400 mt-0.5 truncate">
            {MODELS.find((m) => m.id === modelId)?.name}
          </div>
        </div>
        <div className="p-3 rounded-xl bg-white dark:bg-[#0f1513] border border-slate-200 dark:border-white/10 flex items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="text-[10.5px] font-mono text-slate-500 dark:text-slate-500 uppercase">
              Approval Safety
            </div>
            <div className="text-xs font-mono font-semibold text-slate-800 dark:text-slate-300 mt-0.5 flex items-center gap-1 truncate">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400 shrink-0" />
              <span>You approve each</span>
            </div>
          </div>
          <button
            type="button"
            disabled={isBusy || running}
            onClick={onTriage}
            title="Run file checks on added files and fetch the target page"
            className="h-7 px-2.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 dark:bg-emerald-500 dark:hover:bg-emerald-400 text-white dark:text-slate-950 font-semibold text-[11px] flex items-center gap-1 shrink-0 transition disabled:opacity-50"
          >
            <Play className="w-3 h-3" />
            <span>Quick Triage</span>
          </button>
        </div>
      </div>

      {/* Streaming Terminal Output Card */}
      <div className="flex-1 min-h-0 rounded-2xl bg-slate-900 dark:bg-[#0f1513] border border-slate-700 dark:border-white/10 flex flex-col overflow-hidden">
        <div className="h-9 px-4 bg-slate-800 dark:bg-white/5 border-b border-slate-700 dark:border-white/10 flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2">
            <TerminalIcon className="w-3.5 h-3.5 text-emerald-400" />
            <span className="font-mono text-xs font-semibold text-emerald-50">
              Tool Output
            </span>
          </div>
          <span className="font-mono text-[10px] text-emerald-300 font-semibold">
            {challenge.terminalLines.length} lines
          </span>
        </div>

        <div
          ref={scrollRef}
          className="flex-1 overflow-y-auto p-4 font-mono text-[11.5px] leading-relaxed space-y-1.5 text-emerald-100 tabular-nums"
        >
          {challenge.terminalLines.map((line) => {
            const levelColor =
              line.level === 'cmd'
                ? 'text-emerald-300 font-semibold'
                : line.level === 'success'
                ? 'text-emerald-400'
                : line.level === 'warn'
                ? 'text-amber-300'
                : line.level === 'error'
                ? 'text-red-400'
                : 'text-slate-300';
            return (
              <div key={line.id} className="flex items-start gap-2.5">
                <span className="text-slate-500 shrink-0">{line.timestamp}</span>
                <span className="text-emerald-500/80 shrink-0 w-24 truncate">
                  [{line.workerName}]
                </span>
                <span className={`${levelColor} break-all`}>{line.text}</span>
              </div>
            );
          })}
          {running && (
            <pre className="whitespace-pre-wrap break-all text-emerald-100">{live || 'Running...'}</pre>
          )}
        </div>

        {/* Your own commands: recorded like any other run. */}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const command = line.trim();
            if (!command || running || isBusy) return;
            setLine('');
            onRun(command).then((ok) => {
              if (!ok) setLine((now) => now || command);
            });
          }}
          className="shrink-0 flex items-center gap-2 px-3 py-2 border-t border-slate-700 dark:border-white/10"
        >
          <span className="font-mono text-xs text-emerald-400">$</span>
          <input
            value={line}
            onChange={(e) => setLine(e.target.value)}
            placeholder="Run a command (no pipes or redirects)"
            aria-label="Command"
            spellCheck={false}
            className="flex-1 bg-transparent font-mono text-xs text-emerald-100 focus:outline-none"
          />
          {running ? (
            <button type="button" onClick={onStop} className="h-7 px-3 rounded-lg bg-red-600 text-white text-xs font-semibold">
              Stop
            </button>
          ) : (
            <button type="submit" disabled={!line.trim() || isBusy} className="h-7 px-3 rounded-lg bg-emerald-600 text-white text-xs font-semibold disabled:opacity-50">
              Run
            </button>
          )}
        </form>
      </div>
    </div>
  );
}
