import { launchGreeting } from '../greeting';
import {
  ArrowUp,
  Camera,
  FileUp,
  Globe,
  Info,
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
  type TargetAnswer,
  type ThemeMode,
} from '../types';
import { splitNotice } from './notice';
import { TargetCard } from './TargetCard';
import { ScanCard } from './ScanCard';
import { ConnectionMenu } from './ConnectionMenu';
import { ModelPicker } from './ModelPicker';
import { api, type RemoteState } from '../api';
import { AssistantPresence } from './AssistantPresence';
import { ToolCard } from './ToolCard';
import { ErrorBoundary } from './ErrorBoundary';
import type { VoiceOrbState } from '../orb/VoiceOrb';
import { pieces } from '../browser/links';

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
  onResolveApproval: (approvalId: string, decision: 'approved' | 'rejected', confirm?: string, isolated?: boolean) => void;
  onVerifyTarget: (answer: TargetAnswer) => void;
  onChooseScan: (depth: 'quick' | 'standard' | 'deep') => void;
  onPickFile: () => void;
  onOpenInBench: (program: string, args: string) => void;
  onOpenScreenCapture: () => void;
  onConnectionChange: (state: RemoteState) => void;
  live: string;
  onOpenStudioTab: (tab: StudioTab) => void;
  /** The clean first screen: no conversation yet, nothing else on screen. */
  home: boolean;
  onNewChat: () => void;
  /** The right bar has no room: its choices of machine and model are shown in the header instead. */
  barHidden: boolean;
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
  onVerifyTarget,
  onChooseScan,
  onPickFile,
  onOpenInBench,
  onOpenScreenCapture,
  onConnectionChange,
  live,
  onOpenStudioTab,
  home,
  onNewChat,
  barHidden,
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
  const feedEndRef = useRef<HTMLDivElement | null>(null);
  const model = MODELS.find((m) => m.id === modelId)!;
  // Web mode: the question goes to a web search, with nothing else about the challenge. Only Claude can.
  const [webOn, setWebOn] = useState(false);
  const web = webOn && !model.local;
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
          className="px-3 py-1 rounded-full border bg-white dark:bg-[#181D27] border-[#DFE4EC] dark:border-[#262E3D] shadow-[0_1px_2px_rgba(0,0,0,0.03)] hover:bg-zinc-50 dark:hover:bg-[#1F2633] hover:border-emerald-500/60 text-[11.5px] font-medium text-zinc-700 dark:text-zinc-300 whitespace-nowrap transition disabled:opacity-50"
        >
          {label}
        </button>
      ))}
    </div>
  );
  const iconBtn =
    'h-8 w-8 rounded-lg flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 hover:text-slate-800 dark:hover:text-slate-100 transition';

  const newChat = (
    <button
      type="button"
      onClick={onNewChat}
      title="New chat"
      aria-label="New chat"
      className="h-8 px-2 rounded-lg flex items-center gap-1.5 text-[12.5px] font-medium text-slate-700 dark:text-slate-200 hover:bg-slate-200/70 dark:hover:bg-white/8 whitespace-nowrap shrink-0"
    >
      <Plus className="w-4 h-4" /> <span className="@max-lg:hidden">New chat</span>
    </button>
  );
  const machineAndModel = barHidden && (
    <>
      <ConnectionMenu onChanged={onConnectionChange} />
      <ModelPicker modelId={modelId} onSelectModel={onSelectModel} />
    </>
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
        <div className="flex items-center justify-between pt-2 mt-1 border-t border-black/[0.04] dark:border-white/[0.05]">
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

  if (home) {
    return (
      <section className="relative flex-1 min-w-[300px] h-full flex flex-col min-h-0 overflow-hidden bg-slate-50 dark:bg-[#0a0e0d]">
        <div className="absolute top-2 left-3 z-20">{newChat}</div>
        <div className="absolute top-2 right-3 z-20 flex items-center gap-2">{machineAndModel}</div>
        <div className="flex-1 min-h-0 flex items-center justify-center px-6 pb-6">
          <ErrorBoundary quiet label="orb">
            <AssistantPresence
              state={orbState}
              // The clean first screen always asks; only real activity (typing, thinking, loading) changes it.
              caption={isBusy || resolvingApprovalId || prompt.trim() ? orbCaption : launchGreeting()}
              level={orbLevel}
              theme={theme}
              variant="hero"
              // The centrepiece: as large as the window allows.
              size={Math.round(Math.max(190, Math.min(330, window.innerHeight * 0.38)))}
            />
          </ErrorBoundary>
        </div>
        <div className="shrink-0">{composer(true)}</div>
      </section>
    );
  }

  return (
    <section className="relative flex-1 min-w-[300px] h-full flex flex-col min-h-0 overflow-hidden bg-slate-50 dark:bg-[#0a0e0d]">
      {/* Header */}
      <header className="@container relative z-20 h-12 shrink-0 px-4 border-b border-slate-200 dark:border-white/8 flex items-center gap-2">
        {newChat}
        <span aria-hidden className="h-4 w-px bg-slate-200 dark:bg-white/10 shrink-0" />
        <div className="min-w-0 flex items-center gap-2">
          <span className="text-[13px] font-semibold text-zinc-900 dark:text-zinc-100 truncate">
            {activeChallenge.name}
          </span>
          <span className="px-1.5 py-0.5 rounded text-[10px] font-mono bg-black/[0.05] text-zinc-500 dark:bg-white/[0.06] dark:text-zinc-400 shrink-0 @max-sm:hidden">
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

        <div className="ml-auto flex items-center gap-2 shrink-0">{machineAndModel}</div>
      </header>

      {!empty && !orbElsewhere && (
        <ErrorBoundary quiet label="orb">
          <AssistantPresence state={orbState} caption={orbCaption} level={orbLevel} theme={theme} />
        </ErrorBoundary>
      )}

      {/* The home screen is no challenge yet, so it has nothing to ask about. */}
      {!home && (
        <div className="px-5 pt-2 shrink-0 empty:hidden">
          <TargetCard challenge={activeChallenge} busy={isBusy || resolvingApprovalId !== null} onAnswer={onVerifyTarget} />
          <ScanCard challenge={activeChallenge} busy={isBusy || resolvingApprovalId !== null} onChosen={onChooseScan} />
        </div>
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
                        Open the plan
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
              <div key={msg.id} data-approval={msg.approval?.id} className={mine ? 'flex justify-end' : 'pl-3.5 border-l-2 border-emerald-500/60 space-y-2.5 max-w-[92%]'}>
                {mine ? (
                  <div className="max-w-[75%] rounded-2xl rounded-br-sm px-3.5 py-2.5 bg-[#DCF2E8] border border-[#BDE5D3] dark:bg-emerald-500/15 dark:border-emerald-500/25 text-[13px] leading-relaxed text-zinc-900 dark:text-emerald-100 whitespace-pre-wrap [overflow-wrap:anywhere]">
                    <MessageBody text={msg.text} onOpenLink={onOpenLink} />
                  </div>
                ) : (
                  <>
                    <div className="flex items-center gap-2 text-[11px] text-slate-500">
                      <span className="font-semibold text-slate-800 dark:text-slate-100">Phantom Agent</span>
                      <span>{msg.timestamp}</span>
                      {msg.modelLabel && (
                        <span className="px-1.5 rounded bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 font-medium text-[10px]">{msg.modelLabel}</span>
                      )}
                    </div>
                    {(() => {
                      // The app's own note at the end of a reply (a refused command, a paused challenge) is shown
                      // as a quiet notice box, not as part of the answer.
                      const shown = msg.approval
                        ? msg.text.replace(/```run[\s\S]*?```/, '').replace(/\n{3,}/g, '\n\n').trim()
                        : msg.text;
                      const { body, notice } = msg.isError ? { body: shown, notice: '' } : splitNotice(shown);
                      return (
                        <>
                          <div
                            className={`text-[13px] leading-[1.6] whitespace-pre-wrap [overflow-wrap:anywhere] ${
                              msg.isError
                                ? 'rounded-xl border border-red-400/50 bg-red-500/8 px-3 py-2 text-red-700 dark:text-red-300'
                                : 'text-zinc-700 dark:text-zinc-300'
                            }`}
                          >
                            {/* The tool card below already shows the command. */}
                            <MessageBody text={body} isError={msg.isError} onOpenLink={onOpenLink} />
                          </div>
                          {notice && (
                            <div className="mt-2 px-3 py-2 rounded-lg border text-[11.5px] leading-relaxed flex items-start gap-2 bg-zinc-100/90 border-zinc-200/90 text-zinc-600 dark:bg-amber-500/[0.07] dark:border-amber-500/20 dark:text-amber-200/80">
                              <Info className="w-3.5 h-3.5 shrink-0 mt-0.5 text-emerald-500" />
                              <span>{notice}</span>
                            </div>
                          )}
                        </>
                      );
                    })()}
                    {msg.approval && (
                      <ToolCard
                        approval={msg.approval}
                        isResolving={resolvingApprovalId === msg.approval.id}
                        live={live}
                        onResolve={(decision, confirm, isolated) => onResolveApproval(msg.approval!.id, decision, confirm, isolated)}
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
                  <div className="max-w-[75%] rounded-2xl rounded-br-sm px-3.5 py-2.5 bg-[#DCF2E8] border border-[#BDE5D3] dark:bg-emerald-500/15 dark:border-emerald-500/25 text-[13px] leading-relaxed text-zinc-900 dark:text-emerald-100 whitespace-pre-wrap [overflow-wrap:anywhere]">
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
