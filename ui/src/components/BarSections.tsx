import { Copy, ExternalLink, Pencil, Square } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Challenge } from '../types';
import { flagsToShow, type Waiting } from './barStatus';

export function Section({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="space-y-2">
      <div className="h-4 flex items-center justify-between">
        <h2 className="text-[10.5px] font-mono font-semibold uppercase tracking-wider text-slate-500">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

const small = 'h-5 w-5 shrink-0 rounded flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/10';

/** What is happening and what waits for you. It stays put while the chat scrolls. */
export function RightNow({ label, output, waiting, onStop, onShow }: {
  label: string | null;
  output: string;
  waiting: Waiting[];
  onStop: () => void;
  onShow: (w: Waiting) => void;
}) {
  return (
    <Section title="Right now">
      {label ? (
        <div className="space-y-1.5">
          <div className="flex items-center gap-2 text-[12px] text-slate-800 dark:text-slate-100">
            <span className="w-1.5 h-1.5 shrink-0 rounded-full bg-amber-500 animate-pulse" />
            {label}
          </div>
          {output && <div className="font-mono text-[10.5px] text-slate-500 truncate" title={output}>{output}</div>}
          <button type="button" onClick={onStop} className="w-full h-7 rounded-lg border border-slate-300 dark:border-white/15 hover:border-red-400 hover:text-red-500 text-[11.5px] text-slate-700 dark:text-slate-200 flex items-center justify-center gap-1.5">
            <Square className="w-3 h-3 fill-current" /> Stop
          </button>
        </div>
      ) : (
        <div className="text-[12px] text-slate-500">Nothing running.</div>
      )}
      {waiting.length > 0 && (
        <div className="space-y-1">
          <div className="text-[11px] text-amber-700 dark:text-amber-300">
            {waiting.length} waiting for your OK
          </div>
          {waiting.slice(0, 3).map((w) => (
            <button
              key={w.id}
              type="button"
              onClick={() => onShow(w)}
              title={`Show it in ${w.where === 'chat' ? 'the chat' : 'Plan'}: ${w.command}`}
              className="w-full text-left px-2 py-1 rounded-lg border border-amber-500/40 hover:bg-amber-500/10 font-mono text-[10.5px] text-slate-700 dark:text-slate-200 truncate"
            >
              {w.command}
            </button>
          ))}
        </div>
      )}
    </Section>
  );
}

/** The facts about this challenge that you need again and again. */
export function ThisChallenge({ challenge, onEdit, onOpenTarget, onCopy }: {
  challenge: Challenge;
  onEdit: () => void;
  onOpenTarget: (url: string) => void;
  onCopy: (text: string) => void;
}) {
  const target = challenge.targetUrl.trim();
  const web = /^https?:\/\/\S+$/i.test(target);
  const scope = challenge.scope.split(/[\n,]+/).map((s) => s.trim()).filter(Boolean);
  const label = 'text-[10.5px] text-slate-500';
  const value = 'font-mono text-[11px] text-slate-800 dark:text-slate-100 [overflow-wrap:anywhere]';
  const none = <div className="text-[11px] text-slate-500">Not set</div>;
  return (
    <Section
      title="This challenge"
      action={
        <button type="button" onClick={onEdit} className={small} title="Edit target, scope and flag format" aria-label="Edit this challenge">
          <Pencil className="w-3 h-3" />
        </button>
      }
    >
      <div>
        <div className="flex items-center gap-1">
          <span className={`${label} flex-1`}>Target</span>
          {web && (
            <button type="button" onClick={() => onOpenTarget(target)} className={small} title="Open in the browser" aria-label="Open the target">
              <ExternalLink className="w-3 h-3" />
            </button>
          )}
          {target && (
            <button type="button" onClick={() => onCopy(target)} className={small} title="Copy" aria-label="Copy the target">
              <Copy className="w-3 h-3" />
            </button>
          )}
        </div>
        {target ? <div className={`${value} line-clamp-3 select-text`} title={target}>{target}</div> : none}
      </div>
      <div>
        <div className={label}>Scope{challenge.kind === 'engagement' ? ' (engagement)' : ''}</div>
        {scope.length ? (
          <div className={value} title={scope.join('\n')}>
            {scope.slice(0, 4).map((s) => <div key={s}>{s}</div>)}
            {scope.length > 4 && <div className="text-slate-500">and {scope.length - 4} more</div>}
          </div>
        ) : none}
        {challenge.kind === 'engagement' && challenge.authorisedUntil && <div className={label}>Authorised until {challenge.authorisedUntil}</div>}
      </div>
      <div>
        <div className={label}>Flag format</div>
        {challenge.flagFormat ? <div className={value}>{challenge.flagFormat}</div> : none}
      </div>
    </Section>
  );
}

/** The result you are after, always in view. */
export function FlagsFound({ challenge, onCopy, onManage }: { challenge: Challenge; onCopy: (text: string) => void; onManage: () => void }) {
  const { shown, rejected } = flagsToShow(challenge.flags);
  // A flag-shaped string is not proof: say so until you have checked it.
  const state = { submitted: 'submitted', verified: 'verified', candidate: 'not checked', rejected: 'rejected' } as const;
  return (
    <Section
      title={shown.length ? `Flags found (${shown.length})` : 'Flags found'}
      action={
        <button type="button" onClick={onManage} className="text-[10.5px] text-slate-500 hover:text-emerald-600 dark:hover:text-emerald-300 hover:underline">
          Manage
        </button>
      }
    >
      {shown.length === 0 && <div className="text-[12px] text-slate-500">None yet.</div>}
      {shown.slice(0, 4).map((f) => (
        <div key={f.id} className="rounded-lg border border-slate-300 dark:border-white/12 px-2 py-1.5">
          <div className="flex items-start gap-1">
            <code className="flex-1 min-w-0 font-mono text-[11px] text-emerald-700 dark:text-emerald-300 [overflow-wrap:anywhere] line-clamp-3 select-text" title={f.value}>
              {f.value}
            </code>
            <button type="button" onClick={() => onCopy(f.value)} className={small} title="Copy" aria-label={`Copy ${f.value}`}>
              <Copy className="w-3 h-3" />
            </button>
          </div>
          <div className={`text-[10.5px] ${f.state === 'candidate' ? 'text-amber-700 dark:text-amber-300' : 'text-slate-500'}`}>{state[f.state]}</div>
        </div>
      ))}
      {(shown.length > 4 || rejected > 0) && (
        <div className="text-[10.5px] text-slate-500">
          {[shown.length > 4 ? `${shown.length - 4} more` : '', rejected ? `${rejected} rejected` : ''].filter(Boolean).join(', ')}
        </div>
      )}
    </Section>
  );
}
