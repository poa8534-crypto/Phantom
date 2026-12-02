import { Check, ChevronRight, Eye, Loader2, ShieldAlert, Terminal, X } from 'lucide-react';
import { useState } from 'react';
import type { ApprovalRequest } from '../types';

interface ToolCardProps {
  approval: ApprovalRequest;
  isResolving: boolean;
  /** Output of the tool while it runs. */
  live: string;
  onResolve: (decision: 'approved' | 'rejected', confirm?: string, isolated?: boolean) => void;
  onOpenInBench: (program: string, args: string) => void;
  onOpenRuns: () => void;
}

/**
 * One suggested command, as an inline card in the conversation: collapsed
 * once it is settled, open while it waits for you or is running.
 */
export function ToolCard({ approval, isResolving, live, onResolve, onOpenInBench, onOpenRuns }: ToolCardProps) {
  const pending = approval.status === 'pending';
  const approved = approval.status === 'approved';
  // A command that only reads gets a calmer look: it still needs your yes, but
  // it is not the kind of thing that deserves the same alarm as one that can
  // change, delete or send something.
  const calm = pending && approval.readOnly === true && !approval.confirm;
  const [typed, setTyped] = useState('');
  // Code that only needs the word because it cannot be checked may run isolated instead. A command that
  // names a web address would be pointless without a network, so it starts unticked.
  const canIsolate = !!approval.confirm && !approval.confirmIsolated;
  const [isolated, setIsolated] = useState(!approval.commandPreview.includes('://'));
  const asks = canIsolate && isolated ? null : approval.confirm;
  const held = !!asks && typed.trim().toLowerCase() !== 'confirmed';
  const [open, setOpen] = useState(pending);

  const dot = isResolving
    ? 'bg-amber-400 animate-pulse'
    : calm
      ? 'bg-sky-500'
      : pending
        ? 'bg-amber-500'
        : approved
          ? 'bg-emerald-500'
          : 'bg-slate-400';
  const label = isResolving ? 'Running' : pending ? (calm ? 'Review & run' : 'Needs approval') : approved ? 'Ran' : 'Rejected';
  const expanded = open || pending || isResolving;

  return (
    <div
      className={`rounded-xl border overflow-hidden bg-white dark:bg-[#0f1513] ${
        calm ? 'border-sky-400/40' : pending ? 'border-amber-500/50' : 'border-slate-200 dark:border-white/10'
      }`}
    >
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-expanded={expanded}
        className="w-full px-3 py-2 flex items-center gap-2.5 text-left hover:bg-slate-50 dark:hover:bg-white/4 transition"
      >
        <span className={`w-2 h-2 rounded-full shrink-0 ${dot}`} />
        <Terminal className="w-3.5 h-3.5 shrink-0 text-slate-500" />
        <span className="font-mono text-[12px] text-slate-800 dark:text-slate-100 truncate flex-1 min-w-0">
          {approval.commandPreview}
        </span>
        <span className="text-[10.5px] font-mono text-slate-500 shrink-0">{label}</span>
        <ChevronRight className={`w-3.5 h-3.5 text-slate-400 shrink-0 transition-transform ${expanded ? 'rotate-90' : ''}`} />
      </button>

      {expanded && (
        <div className="px-3 pb-3 pt-1 space-y-2.5 border-t border-slate-100 dark:border-white/6">
          <pre className="mt-2 p-2.5 rounded-lg bg-slate-900 dark:bg-black/60 text-emerald-300 font-mono text-[12px] whitespace-pre-wrap [overflow-wrap:anywhere] select-all">
            {approval.commandPreview}
          </pre>

          {pending &&
            (calm ? (
              <div className="flex items-start gap-2 text-[11.5px] text-sky-800 dark:text-sky-200/90 bg-sky-50 dark:bg-sky-500/8 border border-sky-300/60 dark:border-sky-500/20 rounded-lg px-2.5 py-2">
                <Eye className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                <span>Only reads data; nothing is changed. {approval.riskReason}</span>
              </div>
            ) : (
              <div className="flex items-start gap-2 text-[11.5px] text-amber-800 dark:text-amber-200/90 bg-amber-50 dark:bg-amber-500/8 border border-amber-300/70 dark:border-amber-500/25 rounded-lg px-2.5 py-2">
                <ShieldAlert className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                <span>{approval.riskReason}</span>
              </div>
            ))}

          {isResolving && live && (
            <pre className="max-h-56 overflow-y-auto p-2.5 rounded-lg bg-slate-50 dark:bg-black/40 font-mono text-[11.5px] text-slate-700 dark:text-slate-300 whitespace-pre-wrap [overflow-wrap:anywhere]">
              {live.slice(-6000)}
            </pre>
          )}

          {!pending && !isResolving && approval.resultSummary && (
            <div className="text-[12px] text-slate-600 dark:text-slate-300 [overflow-wrap:anywhere]">
              {approval.resultSummary}
            </div>
          )}

          {pending && canIsolate && (
            <label className="flex items-center gap-1.5 text-[11.5px] text-slate-700 dark:text-slate-300">
              <input type="checkbox" checked={isolated} onChange={(e) => setIsolated(e.target.checked)} />
              Run isolated (no network, challenge folder only)
            </label>
          )}

          {pending && asks && (
            <label className="block text-[11.5px] text-red-700 dark:text-red-300">
              {asks} Type <span className="font-mono font-semibold">confirmed</span> to run it.
              <input
                type="text"
                value={typed}
                onChange={(e) => setTyped(e.target.value)}
                autoComplete="off"
                spellCheck={false}
                aria-label="Type confirmed"
                className="mt-1 block h-8 w-40 px-2.5 rounded-lg font-mono bg-white dark:bg-black/40 border border-red-400/60 text-slate-900 dark:text-slate-100"
              />
            </label>
          )}

          <div className="flex items-center gap-2 pt-0.5">
            {pending && (
              <>
                <button
                  type="button"
                  disabled={isResolving || held}
                  onClick={() => {
                    onResolve('approved', typed, canIsolate ? isolated : undefined);
                    // Typed once, used once.
                    setTyped('');
                  }}
                  className="h-8 px-3.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-semibold text-xs flex items-center gap-1.5 transition disabled:opacity-50"
                >
                  {isResolving ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Check className="w-3.5 h-3.5" />}
                  {isResolving ? 'Running…' : 'Approve & run'}
                </button>
                <button
                  type="button"
                  disabled={isResolving}
                  onClick={() => onResolve('rejected')}
                  className="h-8 px-3 rounded-lg border border-slate-300 dark:border-white/15 hover:border-red-400 hover:text-red-500 text-xs font-medium text-slate-700 dark:text-slate-200 flex items-center gap-1.5 transition disabled:opacity-50"
                >
                  <X className="w-3.5 h-3.5" /> Reject
                </button>
              </>
            )}
            {approved && !isResolving && approval.toolName !== 'desktop' && (
              <button type="button" onClick={onOpenRuns} className="text-xs text-emerald-700 dark:text-emerald-300 hover:underline">
                See the full output
              </button>
            )}
            {/* The bench checks nothing, so a command still waiting for you is not offered there. */}
            {!pending && approval.toolName !== 'desktop' && (
              <button
                type="button"
                onClick={() => onOpenInBench(String(approval.args.program), String(approval.args.line))}
                className="ml-auto text-xs text-slate-500 hover:text-slate-800 dark:hover:text-slate-200 hover:underline"
              >
                Open in tool bench
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
