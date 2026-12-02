import { X } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { api } from '../../api';
import type { AgentModelId, WorkspaceState } from '../../types';
import { MODELS } from '../../types';
import { savedVoice, saveVoice, VOICES } from '../../voice/voices';
import type { useVoice } from '../../voice/useVoice';

type Page = 'general' | 'voice' | 'archive' | 'data';
const PAGES: { id: Page; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'voice', label: 'Voice' },
  { id: 'archive', label: 'Archived chats' },
  { id: 'data', label: 'Data and models' },
];

interface Props {
  open: boolean;
  onClose: () => void;
  dark: boolean;
  onToggleTheme: () => void;
  greetOn: boolean;
  onToggleGreet: () => void;
  modelId: AgentModelId;
  onSelectModel: (m: AgentModelId) => void;
  voice: ReturnType<typeof useVoice>;
  onToast: (message: string) => void;
  onWorkspace: (state: WorkspaceState) => void;
}

const select =
  'h-8 max-w-[220px] px-2 rounded-lg bg-white dark:bg-[#0d1110] border border-slate-300 dark:border-white/12 text-[12px] text-slate-900 dark:text-slate-100';
const button =
  'h-8 px-3 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[12px] disabled:opacity-50';

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 py-2.5 border-b border-slate-200 dark:border-white/8 last:border-0">
      <div className="min-w-0">
        <div className="text-[12.5px] text-slate-900 dark:text-slate-100">{label}</div>
        {hint && <div className="text-[11px] text-slate-500">{hint}</div>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

function Switch({ on, label, onClick }: { on: boolean; label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onClick={onClick}
      className={`h-5 w-9 rounded-full p-0.5 transition ${on ? 'bg-emerald-600' : 'bg-slate-400'}`}
    >
      <span className={`block h-4 w-4 rounded-full bg-white transition-transform ${on ? 'translate-x-4' : ''}`} />
    </button>
  );
}

function VoicePage({ voice }: { voice: Props['voice'] }) {
  const [name, setName] = useState(savedVoice);
  const [pace, setPace] = useState(voice.getPace);
  return (
    <>
      <Row label="Voice" hint="Used for everything read aloud. The backup voice (Piper) has no choice of voice.">
        <select aria-label="Voice" className={select} value={name} onChange={(e) => { setName(e.target.value); saveVoice(e.target.value); }}>
          {VOICES.map((v) => (
            <option key={v.id} value={v.id}>{v.label}</option>
          ))}
        </select>
      </Row>
      <Row label="Speaking pace" hint={`${pace.toFixed(2)}× · saying "talk faster" changes this too`}>
        <input
          type="range" aria-label="Speaking pace" min={0.7} max={1.6} step={0.05} value={pace}
          onChange={(e) => { const v = Number(e.target.value); setPace(v); voice.setPace(v); }}
          className="w-40 accent-emerald-600"
        />
      </Row>
      <Row label="Try it" hint="Plays one sentence with the voice and pace above.">
        <button type="button" className={button} onClick={voice.preview}>Play sample</button>
      </Row>
      <Row label={`Listen for “${voice.wakePhrase ?? 'hey jarvis'}”`} hint="The microphone stays open. Nothing is recorded until the phrase is heard.">
        <Switch on={voice.alwaysOn} label="Listen for the wake phrase" onClick={() => voice.setAlwaysOn(!voice.alwaysOn)} />
      </Row>
      <Row label="Let me interrupt" hint="Talk over a reply. Best with headphones.">
        <Switch on={voice.bargeIn} label="Let me interrupt" onClick={() => voice.setBargeIn(!voice.bargeIn)} />
      </Row>
      <Row label="Echo cancelling" hint="For room speakers, so it does not hear itself.">
        <Switch on={voice.echoCancel} label="Echo cancelling" onClick={() => voice.setEchoCancel(!voice.echoCancel)} />
      </Row>
    </>
  );
}

function ArchivePage({ onToast, onWorkspace }: Pick<Props, 'onToast' | 'onWorkspace'>) {
  const [list, setList] = useState<{ id: string; name: string; category: string }[] | null>(null);
  const [error, setError] = useState('');
  const [armed, setArmed] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const load = () => api.archived().then(setList).catch((e) => setError(String(e)));
  useEffect(() => {
    load();
  }, []);

  const act = async (action: () => Promise<WorkspaceState>, done: string) => {
    setBusy(true);
    try {
      onWorkspace(await action());
      onToast(done);
      await load();
    } catch (e) {
      onToast(String(e));
    } finally {
      setArmed(null);
      setBusy(false);
    }
  };

  if (error) return <p className="py-3 text-red-500">{error}</p>;
  if (!list) return <p className="py-3">Loading...</p>;
  if (!list.length) return <p className="py-3 text-slate-500">Nothing is archived. Archiving a chat in the sidebar puts it here.</p>;
  return (
    <ul>
      {list.map((c) => (
        <li key={c.id} className="flex items-center gap-3 py-2 border-b border-slate-200 dark:border-white/8 last:border-0">
          <div className="min-w-0 flex-1">
            <div className="truncate text-[12.5px] text-slate-900 dark:text-slate-100">{c.name}</div>
            <div className="text-[11px] font-mono text-slate-500">{c.category}</div>
          </div>
          <button type="button" disabled={busy} className={button} aria-label={`Restore ${c.name}`} onClick={() => act(() => api.archive(c.id, false), 'Restored')}>
            Restore
          </button>
          <button
            type="button"
            disabled={busy}
            aria-label={`Delete ${c.name}`}
            onClick={() => (armed === c.id ? act(() => api.remove(c.id), 'Deleted') : setArmed(c.id))}
            className={armed === c.id ? 'h-8 px-3 rounded-lg bg-red-600 text-white text-[12px]' : button}
          >
            {armed === c.id ? 'Delete for good?' : 'Delete'}
          </button>
        </li>
      ))}
    </ul>
  );
}

function DataPage({ onToast }: Pick<Props, 'onToast'>) {
  const [offline, setOffline] = useState<boolean | null>(null);
  const [saved, setSaved] = useState('');
  useEffect(() => {
    api.routing().then((r) => setOffline(r.offline)).catch((e) => onToast(String(e)));
  }, []);
  return (
    <>
      <Row label="Offline: local models only" hint="Agent roles use the models on the computer doing the work.">
        <Switch
          on={!!offline}
          label="Offline mode"
          onClick={() => api.setOffline(!offline).then((r) => setOffline(r.offline)).catch((e) => onToast(String(e)))}
        />
      </Row>
      <Row label="Back up my work" hint={saved || 'Saves a copy of the database.'}>
        <button type="button" className={button} onClick={() => api.backup().then((p) => setSaved(`Saved to ${p}`)).catch((e) => onToast(String(e)))}>
          Back up now
        </button>
      </Row>
      <Row label="Local model" hint="Unloading frees video memory.">
        <button type="button" className={button} onClick={() => api.unloadModel().then(() => onToast('Local model unloaded')).catch((e) => onToast(String(e)))}>
          Unload
        </button>
      </Row>
    </>
  );
}

export function SettingsModal(props: Props) {
  const { open, onClose } = props;
  const [page, setPage] = useState<Page>('general');
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [open, onClose]);
  if (!open) return null;

  return (
    <div data-covers className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div role="dialog" aria-modal="true" aria-label="Settings" className="w-full max-w-2xl h-[460px] max-h-full flex flex-col rounded-2xl bg-slate-50 dark:bg-[#0b0f0e] border border-slate-200 dark:border-white/10 text-xs text-slate-700 dark:text-slate-200 overflow-hidden">
        <div className="flex items-center justify-between px-4 h-11 border-b border-slate-200 dark:border-white/8">
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">Settings</h3>
          <button type="button" onClick={onClose} aria-label="Close settings">
            <X className="w-4 h-4" />
          </button>
        </div>
        <div className="flex-1 min-h-0 flex">
          <div className="w-40 shrink-0 p-2 space-y-1 border-r border-slate-200 dark:border-white/8">
            {PAGES.map((p) => (
              <button
                key={p.id}
                type="button"
                aria-current={page === p.id ? 'page' : undefined}
                onClick={() => setPage(p.id)}
                className={`w-full text-left h-8 px-2.5 rounded-lg text-[12px] ${page === p.id ? 'bg-slate-200 dark:bg-white/10 text-slate-900 dark:text-white' : 'hover:bg-slate-200/60 dark:hover:bg-white/5'}`}
              >
                {p.label}
              </button>
            ))}
          </div>
          <div className="flex-1 min-w-0 overflow-y-auto px-4 py-2">
            {page === 'general' && (
              <>
                <Row label="Dark mode">
                  <Switch on={props.dark} label="Dark mode" onClick={props.onToggleTheme} />
                </Row>
                <Row label="Greet me when the app opens">
                  <Switch on={props.greetOn} label="Greet me when the app opens" onClick={props.onToggleGreet} />
                </Row>
                <Row label="Model that answers" hint="The same choice as Runner in the right bar.">
                  <select aria-label="Model that answers" className={select} value={props.modelId} onChange={(e) => props.onSelectModel(e.target.value as AgentModelId)}>
                    {MODELS.map((m) => (
                      <option key={m.id} value={m.id}>{m.name}</option>
                    ))}
                  </select>
                </Row>
              </>
            )}
            {page === 'voice' && <VoicePage voice={props.voice} />}
            {page === 'archive' && <ArchivePage onToast={props.onToast} onWorkspace={props.onWorkspace} />}
            {page === 'data' && <DataPage onToast={props.onToast} />}
          </div>
        </div>
      </div>
    </div>
  );
}
