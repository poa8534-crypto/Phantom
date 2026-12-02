import { ShieldCheck, ShieldQuestion, ShieldX } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Challenge, TargetAnswer } from '../types';

const box = 'mx-auto w-full max-w-3xl rounded-xl border px-3.5 py-3 space-y-2 text-[12.5px] text-slate-800 dark:text-slate-100';
const option = 'h-8 px-3 rounded-lg border border-slate-300 dark:border-white/15 hover:border-emerald-500 text-xs font-medium disabled:opacity-50';
const field = 'h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-black/40 border border-slate-200 dark:border-white/10 text-xs';

/** "May you test this?" Nothing touches a target until this is answered, by a click. */
export function TargetCard({ challenge, busy, onAnswer }: { challenge: Challenge; busy: boolean; onAnswer: (a: TargetAnswer) => void }) {
  const v = challenge.verification;
  const [form, setForm] = useState<'client' | 'contest' | null>(null);
  const [by, setBy] = useState('');
  const [until, setUntil] = useState('');
  const [platform, setPlatform] = useState('');
  const [isolated, setIsolated] = useState(false);
  const [change, setChange] = useState(false);
  useEffect(() => {
    setForm(null);
    setBy('');
    setUntil('');
    setPlatform('');
    setIsolated(false);
    setChange(false);
  }, [challenge.id, v?.state, v?.drift]);

  // A paired computer running an older build sends none.
  if (!v || (v.state === 'no-target' && !v.drift)) return null;
  const asking = !!v.drift || v.state === 'needed' || v.state === 'expired' || change;

  if (!asking) {
    const ok = v.state === 'verified';
    return (
      <div className={`mx-auto w-full max-w-3xl flex items-center gap-2 text-[11.5px] ${ok ? 'text-emerald-700 dark:text-emerald-300' : 'text-slate-500'}`}>
        {ok ? <ShieldCheck className="w-3.5 h-3.5 shrink-0" /> : <ShieldX className="w-3.5 h-3.5 shrink-0" />}
        <span className="min-w-0 truncate">
          {ok
            ? `Confirmed for testing: ${v.hosts.join(', ')}${v.answer === 'client' ? ` (${v.by}, until ${v.until})` : ''}`
            : 'Not allowed to test: nothing is sent to this target.'}
        </span>
        <button type="button" className="underline shrink-0" onClick={() => setChange(true)}>Change</button>
      </div>
    );
  }

  const send = (a: TargetAnswer) => {
    setChange(false);
    onAnswer(a);
  };
  const engagement = challenge.kind === 'engagement';
  return (
    <div role="group" aria-label="Permission to test" className={`${box} border-amber-500/50 bg-amber-50/70 dark:bg-amber-500/8`}>
      <div className="flex items-start gap-2">
        <ShieldQuestion className="w-4 h-4 mt-0.5 shrink-0 text-amber-600" />
        <div className="min-w-0 [overflow-wrap:anywhere]">
          <div className="font-semibold">
            {v.drift ? `A new address turned up: ${v.drift}` : v.state === 'expired' ? 'The permission has run out' : `Target: ${v.hosts.join(', ')}`}
          </div>
          <div>{v.drift ? 'Is this one yours too, or do you have permission to test it?' : 'Is this yours, or do you have permission to test it?'}</div>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        {!engagement && <button type="button" className={option} disabled={busy} onClick={() => send({ answer: 'lab' })}>Practice lab</button>}
        <button type="button" className={option} disabled={busy} aria-pressed={form === 'client'} onClick={() => setForm('client')}>Client or company</button>
        {!engagement && <button type="button" className={option} disabled={busy} aria-pressed={form === 'contest'} onClick={() => setForm('contest')}>Contest box</button>}
        <button type="button" className={option} disabled={busy} onClick={() => send({ answer: 'no' })}>No, or not sure</button>
      </div>
      {form === 'client' && (
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            <input className={field} placeholder="Who allowed it" aria-label="Who allowed it" value={by} onChange={(e) => setBy(e.target.value)} />
            <label className="flex items-center gap-1.5">
              Until <input type="date" className={field} value={until} onChange={(e) => setUntil(e.target.value)} />
            </label>
            <button type="button" className={option} disabled={busy || !by.trim() || !until} onClick={() => send({ answer: 'client', by, until })}>Confirm</button>
          </div>
          <div className="text-slate-500">Client work stays on this computer: only Qwen or Inkling can be used for it.</div>
        </div>
      )}
      {form === 'contest' && (
        <div className="flex flex-wrap items-center gap-2">
          <input className={field} placeholder="Challenge platform" aria-label="Challenge platform" value={platform} onChange={(e) => setPlatform(e.target.value)} />
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={isolated} onChange={(e) => setIsolated(e.target.checked)} /> It is isolated for the contest
          </label>
          <button type="button" className={option} disabled={busy || !platform.trim() || !isolated} onClick={() => send({ answer: 'contest', platform, isolated })}>Confirm</button>
        </div>
      )}
      <div className="text-slate-500">Practice platforms may forbid automated scanning: check their rules.</div>
    </div>
  );
}
