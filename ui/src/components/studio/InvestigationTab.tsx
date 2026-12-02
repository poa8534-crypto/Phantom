import { useEffect, useState } from 'react';
import { api, type Routing } from '../../api';
import type { Challenge, Experiment, Hypothesis } from '../../types';
import { button, card, code, faint, field, primary, title } from './ui';

interface Props {
  challenge: Challenge;
  busy: boolean;
  /** Run a long backend action; the app shows its result and blocks others. */
  onWork: (action: () => Promise<unknown>, done: string) => Promise<boolean>;
  onToast: (message: string) => void;
}

const ROLES: [string, string][] = [
  ['analyst', 'reads evidence'],
  ['planner', 'forms hypotheses'],
  ['operator', 'picks the next step'],
  ['writer', 'writes the report'],
];

const STATUS_COLOUR = {
  unverified: 'text-amber-600 dark:text-amber-300',
  supported: 'text-emerald-600 dark:text-emerald-300',
  rejected: 'text-red-600 dark:text-red-400',
};

export function InvestigationTab({ challenge, busy, onWork, onToast }: Props) {
  const [routing, setRouting] = useState<Routing | null>(null);
  const [showAgents, setShowAgents] = useState(false);
  const [agent, setAgent] = useState('');
  const [refused, setRefused] = useState<string[]>([]);
  const [writeup, setWriteup] = useState('');
  const [hypothesis, setHypothesis] = useState('');
  const [finding, setFinding] = useState('');
  // A failed agent step stays on screen: a passing notice is easily missed, and then nothing seems to work.
  const [failed, setFailed] = useState('');
  const id = challenge.id;

  useEffect(() => {
    setRefused([]);
    setWriteup('');
    setAgent('');
    setFailed('');
    api.routing().then(setRouting).catch((e) => onToast(String(e)));
    const listener = api.onAgent((e) => {
      if (e.id !== id) return;
      setAgent(e.state === 'thinking' ? `${e.role} is thinking (${e.model})...` : `${e.role}: ${e.note}`);
    });
    return () => {
      listener.then((stop) => stop());
    };
  }, [id]);

  const record = (command: string, args: Record<string, unknown>) =>
    onWork(() => api.record(command, { id, ...args }), 'Saved');

  /** A step that asks a model. */
  const ask = (action: () => Promise<unknown>, done: string) => {
    setFailed('');
    return onWork(async () => {
      try {
        return await action();
      } catch (e) {
        setFailed(String(e));
        setAgent('');
        throw e;
      }
    }, done);
  };

  const investigate = () =>
    ask(async () => {
      const result = await api.investigate(id);
      setRefused(result.refused);
      return result.challenge;
    }, 'Investigation step finished');

  const autonomous = () =>
    ask(async () => {
      const result = await api.autonomous(id);
      onToast(`Stopped: ${result.reason} (${result.ran} commands)`);
      return result.challenge;
    }, 'Autonomous run ended');

  const waiting = challenge.experiments.filter((e) => e.status === 'pending');
  const tried = challenge.experiments.filter((e) => e.status !== 'pending').reverse();

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-16 space-y-3 text-xs text-slate-800 dark:text-slate-200">
      <div className={card}>
        <div className="flex flex-wrap items-center gap-2">
          <button type="button" className={primary} disabled={busy} onClick={investigate}>
            {challenge.hypotheses.length ? 'Next step' : 'Start investigating'}
          </button>
          <select
            className={field}
            aria-label="Execution mode"
            value={challenge.mode}
            disabled={busy}
            onChange={(e) => onWork(() => api.update(id, { mode: e.target.value }), 'Mode changed')}
          >
            <option value="assisted">Assisted: approve each step</option>
            <option value="guided">Guided: several steps</option>
            {challenge.kind === 'ctf' && <option value="autonomous">Autonomous lab: isolated, no network</option>}
          </select>
          {challenge.mode === 'autonomous' && (
            <button type="button" className={button} disabled={busy} onClick={autonomous}>
              Run on its own
            </button>
          )}
          {challenge.mode === 'guided' && waiting.some((e) => e.readOnly) && (
            <button type="button" className={button} disabled={busy} onClick={() => onWork(() => api.approveReadOnly(id), 'Read-only steps ran')}>
              Approve all read-only
            </button>
          )}
          {busy && (
            <button type="button" className="h-8 px-3 rounded-lg bg-red-600 text-white font-semibold" onClick={() => api.stop()}>
              Stop
            </button>
          )}
          <button type="button" className={`${button} ml-auto`} onClick={() => setShowAgents((v) => !v)}>
            Agents
          </button>
        </div>
        {failed && (
          <div role="alert" className="rounded-lg border border-red-400/50 bg-red-500/8 px-3 py-2 text-red-700 dark:text-red-300 break-words">
            <div>{failed}</div>
            <button type="button" className="mt-1 underline" onClick={() => setShowAgents(true)}>
              Choose another model for the agents
            </button>
          </div>
        )}
        {(agent || busy) && <div className="font-mono text-[11px] text-emerald-600 dark:text-emerald-300">{agent || 'Working...'}</div>}
        {challenge.localOnly && <div className={faint}>Local models only for this work: nothing is sent online.</div>}
        {refused.length > 0 && (
          <details className={faint}>
            <summary>{refused.length} claim(s) or step(s) refused</summary>
            <ul className="list-disc pl-4">{refused.map((r, i) => <li key={i}>{r}</li>)}</ul>
          </details>
        )}
        {showAgents && routing && (
          <div className="border-t border-slate-200 dark:border-white/10 pt-2 space-y-1.5">
            {ROLES.map(([role, does]) => (
              <div key={role} className="flex items-center gap-2">
                <span className="w-20 font-mono">{role}</span>
                <span className={`${faint} flex-1`}>{does}</span>
                <select className={field} value={routing.routes[role]} onChange={(e) => api.setRoute(role, e.target.value).then(setRouting)}>
                  <option value="claude">Claude (online)</option>
                  <option value="qwen">Qwen (this computer)</option>
                  <option value="inkling">Inkling (this computer)</option>
                </select>
              </div>
            ))}
            <label className="flex items-center gap-2">
              <input type="checkbox" checked={routing.offline} onChange={(e) => api.setOffline(e.target.checked).then(setRouting)} />
              Offline: never use the online model
            </label>
            <div className={faint}>One local model fits in video memory at a time, so mixing Qwen and Inkling reloads between agents.</div>
          </div>
        )}
      </div>

      <div className={`${card} border-emerald-500/30`}>
        <div className="flex items-center gap-2">
          <span className={title}>Report</span>
          <button type="button" className={`${button} ml-auto`} onClick={() => api.writeup(id, false).then((w) => setWriteup(w.markdown)).catch((e) => onToast(String(e)))}>
            Writeup from record
          </button>
          <button type="button" className={primary} disabled={busy} onClick={() => ask(async () => { setWriteup((await api.writeup(id, true)).markdown); return null; }, 'Writeup ready')}>
            Ask the writer
          </button>
        </div>
        {writeup ? (
          <>
            <textarea readOnly rows={14} value={writeup} className={`${field} w-full h-auto py-2 font-mono`} />
            <button type="button" className={button} onClick={() => navigator.clipboard.writeText(writeup).then(() => onToast('Copied'))}>Copy</button>
          </>
        ) : (
          <div className={faint}>Nothing written yet. "Writeup from record" is instant and only uses what is already checked; "Ask the writer" asks a model to turn it into prose.</div>
        )}
      </div>

      <div className={card}>
        <div className={title}>Next experiments</div>
        {waiting.length === 0 && <div className={faint}>Nothing waiting. Press the button above, or run your own command in Terminal.</div>}
        {waiting.map((e) => (
          <Step key={e.id} step={e} busy={busy} onDecide={(approve, isolated, confirm) => onWork(() => api.decideStep(id, e.id, approve, isolated, confirm), approve ? 'Step finished' : 'Rejected')} />
        ))}
      </div>

      <div className={card}>
        <div className={title}>Hypotheses</div>
        {challenge.hypotheses.map((h: Hypothesis) => (
          <div key={h.id} className="flex items-start gap-2">
            <span className="font-mono">H{h.id}</span>
            <div className="flex-1 min-w-0">
              <div>{h.text}</div>
              {h.reason && <div className={faint}>{h.reason} {h.source && `[${h.source}]`}</div>}
            </div>
            <select
              aria-label={`Status of H${h.id}`}
              className={`${field} ${STATUS_COLOUR[h.status]}`}
              value={h.status}
              onChange={(e) => record('set_hypothesis', { hypothesis: h.id, status: e.target.value })}
            >
              <option value="unverified">unverified</option>
              <option value="supported">supported</option>
              <option value="rejected">rejected</option>
            </select>
          </div>
        ))}
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (hypothesis.trim()) record('add_hypothesis', { text: hypothesis.trim() }).then((ok) => ok && setHypothesis(''));
          }}
        >
          <input className={`${field} flex-1`} value={hypothesis} onChange={(e) => setHypothesis(e.target.value)} placeholder="Add your own idea" />
          <button className={button} disabled={busy}>Add</button>
        </form>
      </div>

      <div className={card}>
        <div className={title}>Findings</div>
        {challenge.findings.map((f) => (
          <div key={f.id}>
            <div>{f.text}</div>
            <div className={faint}>
              {f.source}
              {f.quote && <> · “{f.quote.slice(0, 160)}”</>}
            </div>
          </div>
        ))}
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (finding.trim()) record('add_finding', { text: finding.trim() }).then((ok) => ok && setFinding(''));
          }}
        >
          <input className={`${field} flex-1`} value={finding} onChange={(e) => setFinding(e.target.value)} placeholder="Add something you found" />
          <button className={button} disabled={busy}>Add</button>
        </form>
      </div>

      {challenge.questions.length > 0 && (
        <div className={card}>
          <div className={title}>Still unknown</div>
          {challenge.questions.map((q) => (
            <div key={q.id} className="flex items-start gap-2">
              <span className="flex-1">{q.text}</span>
              <button type="button" className={button} onClick={() => record('resolve_question', { question: q.id })}>Answered</button>
            </div>
          ))}
        </div>
      )}

      {tried.length > 0 && (
        <div className={card}>
          <div className={title}>Tried</div>
          {tried.map((e) => (
            <div key={e.id}>
              <code className="font-mono text-[11px] break-all">{e.command}</code>
              <div className={faint}>{e.status}: {e.result}</div>
            </div>
          ))}
        </div>
      )}

      <div className={card}>
        <div className="flex items-center gap-2">
          <span className={title}>Timeline</span>
          <button type="button" className={`${button} ml-auto text-[10.5px]`} onClick={() => api.backup().then((f) => onToast(`Backup saved: ${f}`)).catch((e) => onToast(String(e)))}>
            Back up the database
          </button>
        </div>
        {challenge.timeline.slice().reverse().slice(0, 25).map((t, i) => (
          <div key={i} className={`${faint} truncate`}>
            {t.timestamp} · {t.actor} · {t.action} · {t.detail}
          </div>
        ))}
      </div>
    </div>
  );
}

function Step({ step, busy, onDecide }: { step: Experiment; busy: boolean; onDecide: (approve: boolean, isolated: boolean, confirm?: string) => void }) {
  const [isolated, setIsolated] = useState(step.script !== '' || step.command.startsWith('./') || step.command.startsWith("'./"));
  const [typed, setTyped] = useState('');
  const asks = isolated ? step.confirmIsolated : step.confirm;
  return (
    <div className="rounded-xl border border-red-500/40 p-2.5 space-y-1.5">
      {step.purpose && <div>{step.purpose}{step.hypothesis ? ` (tests H${step.hypothesis})` : ''}</div>}
      <div className={code}>{step.command}</div>
      {step.script && <pre className={`${code} max-h-56 overflow-auto`}>{step.script}</pre>}
      {step.expect && <div className={faint}>Expect: {step.expect}</div>}
      {step.warning && <div className="text-[11px] text-amber-600 dark:text-amber-300">{step.warning}</div>}
      {asks && <div className="text-[11px] text-red-600 dark:text-red-300">{asks} Type confirmed to run it.</div>}
      <div className="flex items-center gap-2">
        {asks && (
          <input
            className={`${field} w-32 font-mono`}
            placeholder="type confirmed"
            aria-label="Type confirmed"
            title={asks}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
          />
        )}
        <button
          type="button"
          className={primary}
          disabled={busy || (!!asks && typed.trim().toLowerCase() !== 'confirmed')}
          onClick={() => {
            onDecide(true, isolated, typed);
            setTyped('');
          }}
        >
          Approve &amp; run
        </button>
        <button type="button" className={button} disabled={busy} onClick={() => onDecide(false, false)}>Reject</button>
        <label className="flex items-center gap-1.5 ml-auto">
          <input type="checkbox" checked={isolated} onChange={(e) => setIsolated(e.target.checked)} />
          Isolated (no network, challenge folder only)
        </label>
      </div>
    </div>
  );
}
