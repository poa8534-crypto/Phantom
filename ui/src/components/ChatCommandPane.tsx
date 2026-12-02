import {
  ArrowUp,
  Camera,
  ChevronDown,
  FileUp,
  Folder,
  Globe,
  Mic,
  Plus,
  Pencil,
  Square,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import {
  MODELS,
  type AgentModelId,
  type Challenge,
  type StudioTab,
  type ThemeMode,
} from '../types';
import { ConnectionMenu } from './ConnectionMenu';
import { api, type RemoteState } from '../api';
import { AssistantPresence } from './AssistantPresence';
import { ToolCard } from './ToolCard';
import { ErrorBoundary } from './ErrorBoundary';
import type { VoiceOrbState } from '../orb/VoiceOrb';
import { pieces } from '../browser/links';
import { useDismiss } from '../useDismiss';

/** Most of a streaming reply kept on screen. The full text is saved by the backend. */
const DRAFT_LIMIT = 20_000;
/** Longest message shown in full before it is folded. */
const FOLD_AT = 8_000;
/** Seconds before a request is called slow, for cloud and for local models. */
const SLOW_CLOUD = 60;
const SLOW_LOCAL = 150;

/** Seconds since `active` became true; 0 while idle. */
function useElapsed(active: boolean): number {
  const [secs, setSecs] = useState(0);
  useEffect(() => {
    if (!active) {
      setSecs(0);
      return;
    }
    const start = Date.now();
    const timer = setInterval(() => setSecs(Math.floor((Date.now() - start) / 1000)), 1000);
    return () => clearInterval(timer);
  }, [active]);
  return secs;
}

/** One message's text: never empty, and very long ones are folded. */
function MessageBody({ text, isError, onOpenLink }: { text: string; isError?: boolean; onOpenLink?: (url: string) => void }) {
  const [open, setOpen] = useState(false);
  if (!text.trim()) {
    return (
      <span className="italic text-slate-500 dark:text-emerald-300/60">
        The model sent nothing back. Ask again, or try another model.
      </span>
    );
  }
  const long = !open && text.length > FOLD_AT;
  return (
    <>
      {pieces(long ? text.slice(0, FOLD_AT) + '…' : text).map((piece, i) =>
        piece.link && onOpenLink ? (
          <button
            key={i}
            type="button"
            title="Open in the browser panel"
            onClick={() => onOpenLink(piece.text)}
            className="inline text-left underline text-emerald-700 dark:text-emerald-300 [overflow-wrap:anywhere]"
          >
            {piece.text}
          </button>
        ) : (
          piece.text
        ),
      )}
      {text.length > FOLD_AT && (
        <button
          type="button"
          onClick={() => setOpen((v) => !v)}
          className={`block mt-1 text-[11.5px] font-mono underline ${isError ? 'text-red-600' : 'text-emerald-700 dark:text-emerald-300'}`}
        >
          {open ? 'Show less' : `Show all (${Math.round(text.length / 1000)}k characters)`}
        </button>
      )}
    </>
  );
}

interface ChatCommandPaneProps {
  theme: ThemeMode;
  activeChallenge: Challenge;
  modelId: AgentModelId;
  isBusy: boolean;
  resolvingApprovalId: string | null;
  pendingPrompt: string;
  onSelectModel: (m: AgentModelId) => void;
  onOpenChallengeModal: (editMode: boolean) => void;
  onSendCommand: (prompt: string, web?: boolean) => Promise<boolean>;
  onOpenLink: (url: string) => void;
  /** The investigation panel is already in view, so no button to open it. */
  investigationShown: boolean;
  onStop: () => void;
  onResolveApproval: (approvalId: string, decision: 'approved' | 'rejected') => void;
  onPickFile: () => void;
  onOpenInBench: (program: string, args: string) => void;
  onOpenScreenCapture: () => void;
  onReplayWebScan: () => void;
  onConnectionChange: (state: RemoteState) => void;
  live: string;
  onOpenStudioTab: (tab: StudioTab) => void;
  /** The clean first screen: no conversation yet, nothing else on screen. */
  home: boolean;
  /** Nothing has been explicitly picked yet: sending a question starts a new
   * challenge, rather than silently continuing whatever was open last. */
  homeIsNew: boolean;
  challenges: Challenge[];
  onSelectChallenge: (id: string) => void;
  /** Back to "a new challenge", after having picked an existing one. */
  onResetHome: () => void;
  onNewChallenge: () => void;
  voiceOn: boolean;
  onToggleVoice: () => void;
  /** Reports what the orb is doing, so the voice stage can mirror it. */
  onOrbState?: (state: VoiceOrbState, caption?: string) => void;
  /** The voice stage shows the orb, so the small one in the conversation hides. */
  orbElsewhere?: boolean;
  /** Shared pulse level, so both orbs move together. */
  orbLevelRef?: { current: number };
}

export function ChatCommandPane({
  theme,
  activeChallenge,
  modelId,
  isBusy,
  resolvingApprovalId,
  pendingPrompt,
  onSelectModel,
  onOpenChallengeModal,
  onSendCommand,
  onOpenLink,
  investigationShown,
  onStop,
  onResolveApproval,
  onPickFile,
  onOpenInBench,
  onOpenScreenCapture,
  onReplayWebScan,
  onConnectionChange,
  live,
  onOpenStudioTab,
  home,
  homeIsNew,
  challenges,
  onSelectChallenge,
  onResetHome,
  onNewChallenge,
  voiceOn,
  onToggleVoice,
  onOrbState,
  orbElsewhere = false,
  orbLevelRef,
}: ChatCommandPaneProps) {
  const [prompt, setPrompt] = useState('');
  // Kept here so that streaming a reply redraws only this pane.
  const [draft, setDraft] = useState('');
  // Drives the orb's pulse. Streamed text and keystrokes bump it; it decays
  // on its own so the orb breathes with the activity, not a fixed loop.
  const ownLevel = useRef(0);
  const orbLevel = orbLevelRef ?? ownLevel;
  useEffect(() => {
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(100, now - last);
      last = now;
      orbLevel.current *= Math.exp(-dt / 140);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);
  useEffect(() => {
    setDraft('');
    // Chunks can arrive far faster than the screen redraws, and a model stuck
    // in a loop never stops: gather them per frame and keep only the newest.
    let pending = '';
    let frame = 0;
    const flush = () => {
      frame = 0;
      const chunk = pending;
      pending = '';
      setDraft((old) => {
        const next = old + chunk;
        return next.length > DRAFT_LIMIT ? '…' + next.slice(-DRAFT_LIMIT) : next;
      });
    };
    const listener = api.onReply((id, text) => {
      if (id !== activeChallenge.id) return;
      pending += text;
      orbLevel.current = Math.min(1, 0.45 + text.length / 30);
      if (!frame) frame = requestAnimationFrame(flush);
    });
    return () => {
      if (frame) cancelAnimationFrame(frame);
      listener.then((stop) => stop());
    };
  }, [activeChallenge.id]);
  useEffect(() => {
    if (!isBusy) setDraft('');
  }, [isBusy]);
  const [showModelPopover, setShowModelPopover] = useState(false);
  const [showChallengePicker, setShowChallengePicker] = useState(false);
  const feedEndRef = useRef<HTMLDivElement | null>(null);
  const model = MODELS.find((m) => m.id === modelId)!;
  // Web mode: the question goes to a web search, with nothing else about the challenge. Only Claude can.
  const [webOn, setWebOn] = useState(false);
  const web = webOn && !model.local;
  const modelRef = useDismiss<HTMLDivElement>(showModelPopover, () => setShowModelPopover(false));
  const pickerRef = useDismiss<HTMLDivElement>(showChallengePicker, () => setShowChallengePicker(false));
  const elapsed = useElapsed(isBusy);
  const slow = isBusy && !draft && elapsed >= (model.local ? SLOW_LOCAL : SLOW_CLOUD);

  useEffect(() => {
    // Not "smooth": a second update would cancel it halfway.
    const frame = requestAnimationFrame(() => feedEndRef.current?.scrollIntoView({ block: 'end' }));
    return () => cancelAnimationFrame(frame);
  }, [activeChallenge.messages.length, isBusy, draft]);

  const handleSubmit = () => {
    const trimmed = prompt.trim();
    if (!trimmed || isBusy) return;
    setPrompt('');
    onSendCommand(trimmed, web).then((ok) => {
      if (!ok) setPrompt((now) => now || trimmed);
    });
  };

  const latestArtifactName = activeChallenge.artifacts[0]?.name;

  // A failed reply flashes the orb for a few seconds, then it recovers.
  const lastMsg = activeChallenge.messages[activeChallenge.messages.length - 1];
  const [errorFlashId, setErrorFlashId] = useState<string | null>(null);
  useEffect(() => {
    if (!lastMsg?.isError) return;
    setErrorFlashId(lastMsg.id);
    const t = setTimeout(() => setErrorFlashId(null), 5000);
    return () => clearTimeout(t);
  }, [lastMsg?.id, lastMsg?.isError]);

  const approvalPending = activeChallenge.messages.some((m) => m.approval?.status === 'pending');
  let orbState: VoiceOrbState = 'idle';
  let orbCaption: string | undefined;
  if (isBusy && draft) {
    orbState = 'speaking';
  } else if (isBusy) {
    orbState = model.local ? 'connecting' : 'thinking';
    orbCaption = slow
      ? `Still working (${elapsed}s). Stop it if it looks stuck.`
      : model.local ? 'Loading the model…' : undefined;
  } else if (resolvingApprovalId) {
    orbState = 'thinking';
    orbCaption = 'Running the tool…';
  } else if (prompt.trim()) {
    orbState = 'listening';
  } else if (approvalPending) {
    orbState = 'listening';
    orbCaption = 'Waiting for your OK';
    orbLevel.current = Math.max(orbLevel.current, 0.18);
  } else if (errorFlashId && errorFlashId === lastMsg?.id) {
    orbState = 'failed';
  }

  // Let the app mirror what the orb is doing (the voice stage uses it).
  useEffect(() => {
    onOrbState?.(orbState, orbCaption);
  }, [orbState, orbCaption, onOrbState]);

  const empty = activeChallenge.messages.length === 0 && !isBusy;
  // The analyst/planner/operator pipeline writes to its own panel, not here:
  // say so, rather than let an empty chat look like nothing is happening.
  const investigating = activeChallenge.hypotheses.length > 0 || activeChallenge.experiments.length > 0;
  const suggestions: [string, string][] = [
    ['Where do I start?', 'Where should I start with this challenge? Suggest one command.'],
    ['Explain the output', 'Explain the latest tool output and what to try next.'],
    ['Analyze file', `Suggest one command to analyze ${latestArtifactName || 'the challenge file'}.`],
  ];
  const chips = (
    <div className="flex flex-wrap items-center justify-center gap-1.5">
      {suggestions.map(([label, text]) => (
        <button
          key={label}
          type="button"
          disabled={isBusy}
          onClick={() => onSendCommand(text)}
          className="px-3 py-1.5 rounded-full border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[12px] text-slate-700 dark:text-slate-200 whitespace-nowrap transition disabled:opacity-50"
        >
          {label}
        </button>
      ))}
    </div>
  );
  const iconBtn =
    'h-8 w-8 rounded-lg flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 hover:text-slate-800 dark:hover:text-slate-100 transition';

  const modelPicker = (up: boolean) => (
    <div ref={modelRef} className="relative">
      <button
        type="button"
        onClick={() => setShowModelPopover((v) => !v)}
        className="h-8 px-2.5 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/50 text-[11.5px] font-mono text-slate-700 dark:text-slate-200 flex items-center gap-1.5 transition whitespace-nowrap"
      >
        <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
        <span>
          {model.name}
          <span className={up ? '' : '@max-md:hidden'}>{model.local ? ' · local' : ' · cloud'}</span>
        </span>
        <ChevronDown className="w-3 h-3 opacity-70" />
      </button>

      {showModelPopover && (
        <div data-covers className={`absolute ${up ? 'left-0 bottom-full mb-2' : 'right-0 mt-2'} w-80 rounded-xl border border-slate-200 dark:border-white/12 bg-white dark:bg-[#0f1513] shadow-xl p-2 z-40`}>
          <div className="px-2.5 py-1.5 border-b border-slate-200 dark:border-white/8 mb-1">
            <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">Model</div>
            <div className="text-[11px] text-slate-500">Models only reply with text. You approve every command.</div>
          </div>
          <div className="space-y-1">
            {MODELS.map((m) => (
              <button
                key={m.id}
                type="button"
                onClick={() => {
                  onSelectModel(m.id);
                  setShowModelPopover(false);
                }}
                className={`w-full text-left p-2.5 rounded-lg flex items-start justify-between gap-2 transition ${
                  modelId === m.id
                    ? 'bg-emerald-500/10 border border-emerald-500/40'
                    : 'border border-transparent hover:bg-slate-100 dark:hover:bg-white/5'
                }`}
              >
                <div>
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">{m.name}</div>
                  <div className="text-[11px] text-slate-500">{m.detail}</div>
                </div>
                <span
                  className={`text-[10px] font-mono font-semibold shrink-0 ${
                    m.local ? 'text-emerald-700 dark:text-emerald-300' : 'text-amber-700 dark:text-amber-300'
                  }`}
                >
                  {m.local ? 'LOCAL' : 'CLOUD'}
                </span>
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );

  const composer = (home: boolean) => (
  <div className={`shrink-0 px-5 ${home ? 'pb-8 pt-2' : 'pb-4 pt-2'}`}>
    <div className={`mx-auto w-full ${home ? 'max-w-2xl' : 'max-w-3xl'} space-y-2`}>
      {!home && !empty && chips}
      <div className="rounded-2xl bg-white dark:bg-[#0f1513] border border-slate-300 dark:border-white/12 focus-within:border-emerald-500/70 transition p-2.5">
        <textarea
          rows={2}
          value={prompt}
          onChange={(e) => {
            setPrompt(e.target.value);
            orbLevel.current = Math.min(1, orbLevel.current + 0.5);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault();
              handleSubmit();
            }
          }}
          className="w-full px-1.5 py-0.5 text-[13.5px] text-slate-900 dark:text-slate-50 placeholder-slate-400 dark:placeholder-slate-500 bg-transparent focus:outline-none resize-none leading-relaxed"
          placeholder={
            web
              ? 'Search the web. Only this question is sent: no files, notes or target.'
              : 'Ask about the challenge. The agent suggests a tool; you decide whether it runs.'
          }
        />
        <div className="flex items-center justify-between pt-1">
          <div className="flex items-center gap-0.5">
            <button type="button" onClick={onPickFile} title="Add a file" aria-label="Add a file" className={iconBtn}>
              <FileUp className="w-4 h-4" />
            </button>
            <button type="button" onClick={onOpenScreenCapture} title="Capture the screen" aria-label="Capture the screen" className={iconBtn}>
              <Camera className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={() => setWebOn((v) => !v)}
              disabled={model.local}
              aria-pressed={web}
              title={model.local ? 'Web mode needs Claude' : web ? 'Web mode is on' : 'Web mode: search the web'}
              className={`h-8 px-2 rounded-lg flex items-center gap-1.5 text-[12px] transition disabled:opacity-30 ${
                web
                  ? 'bg-sky-500/15 text-sky-700 dark:text-sky-300'
                  : 'text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 hover:text-slate-800 dark:hover:text-slate-100'
              }`}
            >
              <Globe className="w-4 h-4" />
              Web
            </button>
            {home && <div className="ml-1.5">{modelPicker(true)}</div>}
          </div>
          <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={onToggleVoice}
            aria-label={voiceOn ? 'Stop voice' : 'Talk'}
            title={voiceOn ? 'Stop voice' : 'Talk to the agent'}
            aria-pressed={voiceOn}
            className={`h-8 w-8 rounded-full flex items-center justify-center transition ${
              voiceOn ? 'bg-emerald-600 text-white' : 'text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 hover:text-slate-800 dark:hover:text-slate-100'
            }`}
          >
            <Mic className="w-4 h-4" />
          </button>
          {isBusy ? (
            <button
              type="button"
              onClick={onStop}
              aria-label="Stop"
              title="Stop"
              className="h-8 w-8 rounded-full bg-slate-800 dark:bg-slate-200 text-white dark:text-slate-900 flex items-center justify-center"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
            </button>
          ) : (
            <button
              type="button"
              disabled={!prompt.trim()}
              onClick={handleSubmit}
              aria-label="Send"
              title="Send (Enter)"
              className="h-8 w-8 rounded-full bg-emerald-600 hover:bg-emerald-500 text-white flex items-center justify-center transition disabled:opacity-30"
            >
              <ArrowUp className="w-4 h-4" />
            </button>
          )}
          </div>
        </div>
      </div>
    </div>
  </div>
  );

  const challengePicker = (
    <div ref={pickerRef} className="relative mx-auto w-full max-w-2xl px-5">
      <button
        type="button"
        onClick={() => setShowChallengePicker((v) => !v)}
        className={`h-8 px-3 rounded-lg flex items-center gap-2 text-[12.5px] transition ${
          homeIsNew
            ? 'text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/8'
            : 'text-slate-600 dark:text-slate-300 hover:bg-slate-200/60 dark:hover:bg-white/6'
        }`}
      >
        {homeIsNew ? <Plus className="w-3.5 h-3.5" /> : <Folder className="w-3.5 h-3.5" />}
        <span className="truncate max-w-[260px]">{homeIsNew ? 'New chat' : activeChallenge.name}</span>
        {!homeIsNew && <span className="font-mono text-[11px] text-slate-500">{activeChallenge.category}</span>}
        <ChevronDown className="w-3 h-3 opacity-70" />
      </button>
      {showChallengePicker && (
        <div data-covers className="absolute left-5 bottom-full mb-1 w-80 rounded-xl border border-slate-200 dark:border-white/12 bg-white dark:bg-[#0f1513] shadow-xl p-1.5 z-40 max-h-72 overflow-y-auto">
          {!homeIsNew && (
            <button
              type="button"
              onClick={() => {
                onResetHome();
                setShowChallengePicker(false);
              }}
              className="w-full text-left px-2.5 py-2 rounded-lg flex items-center gap-2 text-xs text-emerald-700 dark:text-emerald-300 hover:bg-slate-100 dark:hover:bg-white/5"
            >
              <Plus className="w-3.5 h-3.5" /> Start a new chat
            </button>
          )}
          <div className="px-2.5 pt-1.5 pb-1 text-[10px] font-mono uppercase tracking-wider text-slate-400">
            Or continue
          </div>
          {challenges.map((c) => (
            <button
              key={c.id}
              type="button"
              onClick={() => {
                onSelectChallenge(c.id);
                setShowChallengePicker(false);
              }}
              className={`w-full text-left px-2.5 py-2 rounded-lg flex items-center justify-between gap-2 transition ${
                !homeIsNew && c.id === activeChallenge.id ? 'bg-emerald-500/10' : 'hover:bg-slate-100 dark:hover:bg-white/5'
              }`}
            >
              <span className="min-w-0">
                <span className="block text-xs font-medium text-slate-900 dark:text-slate-100 truncate">{c.name}</span>
                <span className="block text-[10.5px] font-mono text-slate-500">{c.category}</span>
              </span>
            </button>
          ))}
          <button
            type="button"
            onClick={() => {
              setShowChallengePicker(false);
              onNewChallenge();
            }}
            className="w-full text-left px-2.5 py-2 rounded-lg flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-white/5"
          >
            <Plus className="w-3.5 h-3.5" /> New challenge, with details
          </button>
        </div>
      )}
    </div>
  );

  if (home) {
    return (
      <section className="relative flex-1 min-w-[300px] h-full flex flex-col min-h-0 overflow-hidden bg-slate-50 dark:bg-[#0a0e0d]">
        <div className="absolute top-2 right-3 z-20">
          <ConnectionMenu onChanged={onConnectionChange} />
        </div>
        <div className="flex-1 min-h-0 flex items-center justify-center px-6 pb-6">
          <ErrorBoundary quiet label="orb">
            <AssistantPresence
              state={orbState}
              // The clean first screen always asks; only real activity (typing, thinking, loading) changes it.
              caption={isBusy || resolvingApprovalId || prompt.trim() ? orbCaption : 'What are we solving?'}
              level={orbLevel}
              theme={theme}
              variant="hero"
              size={190}
            />
          </ErrorBoundary>
        </div>
        <div className="shrink-0 space-y-1">
          {challengePicker}
          {composer(true)}
        </div>
      </section>
    );
  }

  return (
    <section className="relative flex-1 min-w-[300px] h-full flex flex-col min-h-0 overflow-hidden bg-slate-50 dark:bg-[#0a0e0d]">
      {/* Header */}
      <header className="@container relative z-20 h-[52px] shrink-0 px-3 border-b border-slate-200 dark:border-white/8 flex items-center gap-2">
        <div className="min-w-0 flex items-center gap-2">
          <span className="text-[13.5px] font-semibold text-slate-900 dark:text-slate-100 truncate">
            {activeChallenge.name}
          </span>
          <span className="text-[11px] font-mono text-emerald-700 dark:text-emerald-300 shrink-0 @max-sm:hidden">
            {activeChallenge.category}
          </span>
          <button
            type="button"
            onClick={() => onOpenChallengeModal(true)}
            title="Edit statement and target"
            aria-label="Edit statement and target"
            className="w-6 h-6 rounded-md flex items-center justify-center text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/70 dark:hover:bg-white/8 shrink-0"
          >
            <Pencil className="w-3 h-3" />
          </button>
        </div>

        <div className="ml-auto flex items-center gap-2 shrink-0">
          <ConnectionMenu onChanged={onConnectionChange} />

          {modelPicker(false)}
        </div>
      </header>

      {!empty && !orbElsewhere && (
        <ErrorBoundary quiet label="orb">
          <AssistantPresence state={orbState} caption={orbCaption} level={orbLevel} theme={theme} />
        </ErrorBoundary>
      )}

      {/* Conversation */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        <div className="mx-auto w-full max-w-3xl px-5 py-5 space-y-5">
          {empty && (
            <ErrorBoundary quiet label="orb">
              <AssistantPresence state={orbState} caption={orbCaption ?? 'What are we solving?'} level={orbLevel} theme={theme} variant="hero">
                {investigating ? (
                  <>
                    <p className="max-w-md text-[12.5px] leading-relaxed text-slate-500">
                      The investigation for this challenge (analyst, planner, operator) is kept in the panel on
                      the right. This chat is a separate conversation, so it stays empty until you ask something here.
                    </p>
                    {!investigationShown && (
                      <button
                        type="button"
                        onClick={() => onOpenStudioTab('investigate')}
                        className="h-8 px-3 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[12.5px] font-medium"
                      >
                        Open the investigation panel
                      </button>
                    )}
                  </>
                ) : (
                  <p className="max-w-md text-[12.5px] leading-relaxed text-slate-500">
                    {activeChallenge.targetUrl ? `Target ${activeChallenge.targetUrl}. ` : ''}
                    Ask a question. I suggest one tool at a time, and nothing runs until you approve it.
                  </p>
                )}
                {chips}
              </AssistantPresence>
            </ErrorBoundary>
          )}

          {activeChallenge.messages.map((msg) => {
            const mine = msg.role === 'operator';
            return (
              <div key={msg.id} className={mine ? 'flex justify-end' : 'space-y-2.5'}>
                {mine ? (
                  <div className="max-w-[85%] rounded-2xl rounded-br-md px-3.5 py-2 bg-emerald-600/15 dark:bg-emerald-500/12 border border-emerald-500/25 text-[13.5px] leading-relaxed text-slate-900 dark:text-slate-50 whitespace-pre-wrap [overflow-wrap:anywhere]">
                    <MessageBody text={msg.text} onOpenLink={onOpenLink} />
                  </div>
                ) : (
                  <>
                    <div className="flex items-center gap-2 text-[11px] text-slate-500">
                      <span className="font-semibold text-slate-700 dark:text-slate-300">Phantom Agent</span>
                      <span className="font-mono">{msg.timestamp}</span>
                      {msg.modelLabel && <span className="font-mono text-emerald-700 dark:text-emerald-400/80">{msg.modelLabel}</span>}
                    </div>
                    <div
                      className={`text-[13.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere] ${
                        msg.isError
                          ? 'rounded-xl border border-red-400/50 bg-red-500/8 px-3 py-2 text-red-700 dark:text-red-300'
                          : 'text-slate-800 dark:text-slate-100'
                      }`}
                    >
                      {/* The tool card below already shows the command. */}
                      <MessageBody
                        text={
                          msg.approval
                            ? msg.text.replace(/```run[\s\S]*?```/, '').replace(/\n{3,}/g, '\n\n').trim()
                            : msg.text
                        }
                        isError={msg.isError}
                        onOpenLink={onOpenLink}
                      />
                    </div>
                    {msg.approval && (
                      <ToolCard
                        approval={msg.approval}
                        isResolving={resolvingApprovalId === msg.approval.id}
                        live={live}
                        onResolve={(decision) => onResolveApproval(msg.approval!.id, decision)}
                        onOpenInBench={onOpenInBench}
                        onOpenRuns={() => onOpenStudioTab('terminal')}
                      />
                    )}
                  </>
                )}
              </div>
            );
          })}

          {isBusy && (
            <div className="space-y-2.5">
              {pendingPrompt && (
                <div className="flex justify-end">
                  <div className="max-w-[85%] rounded-2xl rounded-br-md px-3.5 py-2 bg-emerald-600/15 dark:bg-emerald-500/12 border border-emerald-500/25 text-[13.5px] text-slate-900 dark:text-slate-50 whitespace-pre-wrap [overflow-wrap:anywhere]">
                    {pendingPrompt}
                  </div>
                </div>
              )}
              {draft && (
                <div className="text-[13.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere] text-slate-800 dark:text-slate-100">
                  {draft}
                </div>
              )}
              <div className="flex items-center gap-2.5 text-xs font-mono text-emerald-700 dark:text-emerald-300">
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse" />
                <span>
                  {slow
                    ? `Taking longer than usual (${elapsed}s). Stop it if it looks stuck.`
                    : model.local && !draft ? 'Loading the model and thinking…' : 'Working…'}
                </span>
                <button type="button" onClick={onStop} className="ml-auto underline">
                  Stop
                </button>
              </div>
            </div>
          )}

          <div ref={feedEndRef} />
        </div>
      </div>

      {composer(false)}
    </section>
  );
}
