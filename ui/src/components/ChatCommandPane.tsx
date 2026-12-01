import {
  AlertTriangle,
  ArrowRight,
  Camera,
  Check,
  ChevronDown,
  FileUp,
  Loader2,
  ShieldAlert,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import {
  MODELS,
  type AgentModelId,
  type ApprovalRequest,
  type Challenge,
  type ThemeMode,
} from '../types';
import { ChatMatrixCanvas } from './ChatMatrixCanvas';
import { ConnectionMenu } from './ConnectionMenu';
import { api, type RemoteState } from '../api';
import { AssistantPresence } from './AssistantPresence';
import { ErrorBoundary } from './ErrorBoundary';
import type { VoiceOrbState } from '../orb/VoiceOrb';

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
function MessageBody({ text, isError }: { text: string; isError?: boolean }) {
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
      {long ? text.slice(0, FOLD_AT) + '…' : text}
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
  challenges: Challenge[];
  activeChallenge: Challenge;
  modelId: AgentModelId;
  isBusy: boolean;
  resolvingApprovalId: string | null;
  pendingPrompt: string;
  onSelectModel: (m: AgentModelId) => void;
  onSelectChallenge: (id: string) => void;
  onOpenChallengeModal: (editMode: boolean) => void;
  onSendCommand: (prompt: string) => Promise<boolean>;
  onStop: () => void;
  onResolveApproval: (approvalId: string, decision: 'approved' | 'rejected') => void;
  onPickFile: () => void;
  onOpenInBench: (program: string, args: string) => void;
  onOpenScreenCapture: () => void;
  onReplayWebScan: () => void;
  onConnectionChange: (state: RemoteState) => void;
}

export function ChatCommandPane({
  theme,
  challenges,
  activeChallenge,
  modelId,
  isBusy,
  resolvingApprovalId,
  pendingPrompt,
  onSelectModel,
  onSelectChallenge,
  onOpenChallengeModal,
  onSendCommand,
  onStop,
  onResolveApproval,
  onPickFile,
  onOpenInBench,
  onOpenScreenCapture,
  onReplayWebScan,
  onConnectionChange,
}: ChatCommandPaneProps) {
  const [prompt, setPrompt] = useState('');
  // Kept here so that streaming a reply redraws only this pane.
  const [draft, setDraft] = useState('');
  // Drives the orb's pulse. Streamed text and keystrokes bump it; it decays
  // on its own so the orb breathes with the activity, not a fixed loop.
  const orbLevel = useRef(0);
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
  const [showChalPopover, setShowChalPopover] = useState(false);
  const [showModelPopover, setShowModelPopover] = useState(false);
  const feedEndRef = useRef<HTMLDivElement | null>(null);
  const model = MODELS.find((m) => m.id === modelId)!;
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
    onSendCommand(trimmed).then((ok) => {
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

  return (
    <section className="relative w-full lg:w-[42%] h-1/2 lg:h-full smoked-glass-chat border-b lg:border-b-0 lg:border-r border-slate-200 dark:border-emerald-500/20 flex flex-col min-h-0 overflow-hidden">
      {/* Dedicated Binary Rain Canvas */}
      <ChatMatrixCanvas theme={theme} />

      {/* Chat Header */}
      <header className="relative z-20 h-[52px] shrink-0 px-4 border-b border-slate-200 dark:border-emerald-500/20 flex items-center justify-between gap-2 bg-white/85 dark:bg-black/55 backdrop-blur-md">
        {/* Challenge Selector */}
        <div className="relative min-w-0">
          <button
            type="button"
            onClick={() => {
              setShowModelPopover(false);
              setShowChalPopover((v) => !v);
            }}
            className="flex items-center gap-2 text-left hover:bg-slate-100 dark:hover:bg-emerald-950/60 px-2.5 py-1 -ml-1 rounded-lg border border-transparent hover:border-slate-200 dark:hover:border-emerald-500/25 transition min-w-0"
          >
            <span className="text-xs font-semibold text-slate-900 dark:text-emerald-50 truncate max-w-[140px]">
              {activeChallenge.name}
            </span>
            <span className="text-[10.5px] font-mono text-emerald-700 dark:text-emerald-300 shrink-0">
              · {activeChallenge.category}
            </span>
            <ChevronDown className="w-3.5 h-3.5 text-slate-400 dark:text-emerald-400/70 shrink-0" />
          </button>

          {showChalPopover && (
            <div className="absolute left-0 mt-2 w-80 smoked-glass-heavy rounded-xl border border-slate-200 dark:border-emerald-500/30 p-2.5 z-40">
              <div className="flex items-center justify-between px-2 py-1 mb-1">
                <span className="text-[11px] font-mono font-semibold uppercase tracking-wider text-slate-500 dark:text-emerald-400/70">
                  Challenges
                </span>
                <button
                  type="button"
                  onClick={() => {
                    setShowChalPopover(false);
                    onOpenChallengeModal(false);
                  }}
                  className="text-xs font-medium text-emerald-600 dark:text-emerald-300 hover:underline"
                >
                  + New
                </button>
              </div>

              <div className="space-y-1 max-h-52 overflow-y-auto">
                {challenges.map((c) => {
                  const active = c.id === activeChallenge.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => {
                        onSelectChallenge(c.id);
                        setShowChalPopover(false);
                      }}
                      className={`w-full text-left px-2.5 py-2 rounded-lg flex items-center justify-between gap-2 transition ${
                        active
                          ? 'bg-emerald-50 dark:bg-emerald-950/80 border border-emerald-200 dark:border-emerald-500/40'
                          : 'hover:bg-slate-100 dark:hover:bg-emerald-950/40'
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-900 dark:text-emerald-50 truncate">
                          {c.name}
                        </div>
                        <div className="text-[10.5px] font-mono text-slate-500 dark:text-emerald-400/70 truncate">
                          {c.category} · {c.flags.length} flag(s)
                        </div>
                      </div>
                      <span className="font-mono text-[10px] font-bold text-emerald-700 dark:text-emerald-300 shrink-0">
                        {c.shortCode}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="mt-2 pt-2 border-t border-slate-200 dark:border-emerald-500/20 px-2 flex items-center justify-between">
                <button
                  type="button"
                  onClick={() => {
                    setShowChalPopover(false);
                    onOpenChallengeModal(true);
                  }}
                  className="text-xs text-slate-600 dark:text-emerald-300/85 hover:text-slate-900 dark:hover:text-emerald-50 font-medium"
                >
                  Edit statement &amp; target
                </button>
                <span className="text-[10.5px] font-mono text-slate-400 dark:text-emerald-400/60">
                  Saved locally
                </span>
              </div>
            </div>
          )}
        </div>

        <div className="ml-auto">
          <ConnectionMenu onChanged={onConnectionChange} />
        </div>

        {/* Agent Model Selector */}
        <div className="relative shrink-0">
          <button
            type="button"
            onClick={() => {
              setShowChalPopover(false);
              setShowModelPopover((v) => !v);
            }}
            className="h-7 px-2.5 rounded-lg bg-emerald-50 dark:bg-emerald-950/90 hover:bg-emerald-100 dark:hover:bg-emerald-900/80 border border-emerald-300 dark:border-emerald-500/45 text-emerald-800 dark:text-emerald-300 text-[11px] font-mono font-medium flex items-center gap-1.5 transition whitespace-nowrap"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 pulse-dot" />
            <span>
              {model.name}
              {model.local ? ' · local' : ' · cloud'}
            </span>
            <ChevronDown className="w-3 h-3 opacity-75" />
          </button>

          {showModelPopover && (
            <div className="absolute right-0 mt-2 w-80 smoked-glass-heavy rounded-xl border border-slate-200 dark:border-emerald-500/30 p-2 z-40">
              <div className="px-2.5 py-1.5 border-b border-slate-200 dark:border-emerald-500/20 mb-1">
                <div className="text-xs font-semibold text-slate-900 dark:text-emerald-50">Model</div>
                <div className="text-[11px] text-slate-500 dark:text-emerald-300/70">
                  Models only reply with text. You approve every command.
                </div>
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
                        ? 'bg-emerald-50 dark:bg-emerald-950/75 border border-emerald-200 dark:border-emerald-500/40'
                        : 'hover:bg-slate-100 dark:hover:bg-emerald-950/50'
                    }`}
                  >
                    <div>
                      <div className="text-xs font-semibold text-slate-900 dark:text-emerald-50">{m.name}</div>
                      <div className="text-[11px] text-slate-500 dark:text-emerald-300/70">{m.detail}</div>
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
      </header>

      <ErrorBoundary quiet label="orb">
        <AssistantPresence state={orbState} caption={orbCaption} level={orbLevel} theme={theme} />
      </ErrorBoundary>

      {/* Conversational Feed */}
      <div className="relative z-10 flex-1 overflow-y-auto px-4 py-3.5 space-y-3.5">
        {/* Active Target & Artifact Strip */}
        <div className="chat-card-obsidian flex flex-wrap items-center justify-between gap-2 px-3.5 py-2 rounded-xl text-xs">
          <div className="flex items-center gap-2 min-w-0">
            <span className="w-2 h-2 rounded-full bg-emerald-500 pulse-dot shrink-0" />
            <span className="font-mono font-medium text-emerald-700 dark:text-emerald-300 truncate max-w-[230px]">
              {activeChallenge.targetUrl || 'No target set'}
            </span>
            {latestArtifactName && (
              <>
                <span className="text-slate-400 dark:text-emerald-500/50">+</span>
                <span className="font-mono text-slate-600 dark:text-emerald-200/80 truncate max-w-[130px]">
                  {latestArtifactName}
                </span>
              </>
            )}
          </div>
          <button
            type="button"
            onClick={onPickFile}
            className="text-[11.5px] font-mono font-medium text-emerald-700 dark:text-emerald-300 hover:underline shrink-0"
          >
            + Add file
          </button>
        </div>

        {/* Messages */}
        {activeChallenge.messages.map((msg) => (
          <div key={msg.id} className="space-y-3">
            <div
              className={`chat-card-obsidian p-3.5 rounded-2xl space-y-2 ${
                msg.isError ? 'border-red-400 dark:border-red-500/60' : ''
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  {msg.role === 'agent' && (
                    <span className="w-5 h-5 rounded-md bg-emerald-50 dark:bg-emerald-950 border border-emerald-400 dark:border-emerald-500/60 text-emerald-700 dark:text-emerald-300 font-mono text-[10px] font-bold flex items-center justify-center">
                      AI
                    </span>
                  )}
                  <span className="text-[11px] font-mono font-semibold uppercase tracking-wider text-slate-500 dark:text-emerald-400/75">
                    {msg.role === 'operator' ? 'You' : 'CTFDeck Agent'}
                  </span>
                  <span className="text-[11px] font-mono text-slate-400 dark:text-emerald-500/50">
                    · {msg.timestamp}
                  </span>
                </div>
                {msg.modelLabel && (
                  <span className="text-[10px] font-mono font-medium text-emerald-700 dark:text-emerald-300">
                    {msg.modelLabel}
                  </span>
                )}
              </div>

              <p
                className={`text-[13.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere] ${
                  msg.isError
                    ? 'text-red-700 dark:text-red-300'
                    : 'text-slate-800 dark:text-emerald-100'
                }`}
              >
                {/* The approval card below already shows the command. */}
                <MessageBody
                  text={
                    msg.approval
                      ? msg.text.replace(/```run[\s\S]*?```/, '').replace(/\n{3,}/g, '\n\n').trim()
                      : msg.text
                  }
                  isError={msg.isError}
                />
              </p>

            </div>

            {/* Inline Command Approval Gate Card */}
            {msg.approval && (
              <ApprovalCard
                approval={msg.approval}
                isResolving={resolvingApprovalId === msg.approval.id}
                onResolve={(decision) => onResolveApproval(msg.approval!.id, decision)}
                onOpenInBench={onOpenInBench}
              />
            )}
          </div>
        ))}

        {isBusy && (
          <div className="chat-card-obsidian p-3.5 rounded-2xl space-y-2">
            {pendingPrompt && (
              <p className="text-[12px] text-slate-500 dark:text-emerald-300/70">You: {pendingPrompt}</p>
            )}
            {draft && (
              <p className="text-[13.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere] text-slate-800 dark:text-emerald-100">
                {draft}
              </p>
            )}
            <div className="flex items-center gap-2.5 text-xs font-mono text-emerald-700 dark:text-emerald-300">
              <Loader2 className="w-4 h-4 animate-spin" />
              <span>
                {slow
                  ? `Taking longer than usual (${elapsed}s). Stop it if it looks stuck.`
                  : model.local && !draft ? 'Loading the model and thinking...' : 'Working...'}
              </span>
              <button type="button" onClick={onStop} className="ml-auto underline">
                Stop
              </button>
            </div>
          </div>
        )}

        <div ref={feedEndRef} />
      </div>

      {/* Bottom Composer & Quick Chips */}
      <div className="relative z-20 p-4 pt-2 pb-14 lg:pb-3.5 bg-white/85 dark:bg-black/60 backdrop-blur-md border-t border-slate-200 dark:border-emerald-500/20 shrink-0 space-y-2">
        <div className="flex items-center gap-1.5 overflow-x-auto pb-0.5">
          {[
            ['Where do I start?', 'Where should I start with this challenge? Suggest one command.'],
            ['Explain the output', 'Explain the latest tool output and what to try next.'],
            [
              'Analyze file',
              `Suggest one command to analyze ${latestArtifactName || 'the challenge file'}.`,
            ],
          ].map(([label, text]) => (
            <button
              key={label}
              type="button"
              disabled={isBusy}
              onClick={() => onSendCommand(text)}
              className="px-2.5 py-1 rounded-lg bg-slate-100 dark:bg-emerald-950/70 hover:bg-emerald-50 dark:hover:bg-emerald-900/70 border border-slate-200 dark:border-emerald-500/25 text-[11px] font-mono text-slate-700 dark:text-emerald-200 hover:text-emerald-700 dark:hover:text-emerald-300 whitespace-nowrap transition disabled:opacity-50"
            >
              {label}
            </button>
          ))}
        </div>

        <div className="rounded-2xl bg-slate-50 dark:bg-black/75 border border-slate-300 dark:border-emerald-500/25 p-2.5 focus-within:border-emerald-500 transition">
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
            className="w-full px-1.5 py-0.5 text-[13.5px] text-slate-900 dark:text-emerald-50 placeholder-slate-400 dark:placeholder-emerald-500/45 bg-transparent focus:outline-none resize-none leading-relaxed"
            placeholder="Ask about the challenge. The agent suggests a tool; you decide whether it runs."
          />

          <div className="flex items-center justify-between pt-1.5 mt-1 border-t border-slate-200 dark:border-emerald-500/20">
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={onPickFile}
                className="h-8 px-2.5 rounded-lg hover:bg-slate-200/70 dark:hover:bg-emerald-950/80 text-slate-600 dark:text-emerald-300/80 hover:text-slate-900 dark:hover:text-emerald-300 text-xs font-medium flex items-center gap-1.5 transition"
              >
                <FileUp className="w-3.5 h-3.5" />
                <span>Add File</span>
              </button>

              <button
                type="button"
                onClick={onOpenScreenCapture}
                className="h-8 px-2.5 rounded-lg hover:bg-slate-200/70 dark:hover:bg-emerald-950/80 text-slate-600 dark:text-emerald-300/80 hover:text-slate-900 dark:hover:text-emerald-300 text-xs font-medium flex items-center gap-1.5 transition"
              >
                <Camera className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
                <span>Screen Capture</span>
              </button>
            </div>

            <button
              type="button"
              disabled={isBusy || !prompt.trim()}
              onClick={handleSubmit}
              className="h-8 px-3.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 dark:bg-emerald-500 dark:hover:bg-emerald-400 text-white dark:text-slate-950 font-semibold text-xs flex items-center gap-1.5 transition disabled:opacity-50"
            >
              <span>{isBusy ? 'Working...' : 'Ask'}</span>
              <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}

function ApprovalCard({
  approval,
  isResolving,
  onResolve,
  onOpenInBench,
}: {
  approval: ApprovalRequest;
  isResolving: boolean;
  onResolve: (decision: 'approved' | 'rejected') => void;
  onOpenInBench: (program: string, args: string) => void;
}) {
  const isPending = approval.status === 'pending';
  const isApproved = approval.status === 'approved';

  return (
    <div
      className={`chat-card-obsidian rounded-2xl overflow-hidden transition-all ${
        isPending
          ? 'border-red-500/70 dark:border-red-500/60 shadow-crimson-glow'
          : isApproved
          ? 'border-emerald-500/60'
          : 'border-slate-300 dark:border-emerald-500/20 opacity-90'
      }`}
    >
      <div
        className={`px-4 py-2.5 border-b flex items-center justify-between ${
          isPending
            ? 'bg-red-50 dark:bg-red-950/45 border-red-200 dark:border-red-500/40'
            : isApproved
            ? 'bg-emerald-50 dark:bg-emerald-950/50 border-emerald-200 dark:border-emerald-500/30'
            : 'bg-slate-100 dark:bg-black/60 border-slate-200 dark:border-emerald-500/20'
        }`}
      >
        <div className="flex items-center gap-2">
          <ShieldAlert
            className={`w-4 h-4 ${
              isPending
                ? 'text-red-600 dark:text-red-400'
                : isApproved
                ? 'text-emerald-600 dark:text-emerald-400'
                : 'text-slate-500'
            }`}
          />
          <span className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
            {isPending
              ? 'Command Approval Required'
              : isApproved
              ? 'Approved'
              : 'Command Rejected'}
          </span>
        </div>
        <span
          className={`text-[10px] font-mono font-semibold px-2 py-0.5 rounded border ${
            isPending
              ? 'bg-red-100 dark:bg-red-950 text-red-700 dark:text-red-300 border-red-300 dark:border-red-500/50'
              : isApproved
              ? 'bg-emerald-100 dark:bg-emerald-950 text-emerald-700 dark:text-emerald-300 border-emerald-300 dark:border-emerald-500/50'
              : 'bg-slate-200 dark:bg-black text-slate-600 dark:text-emerald-300/60 border-slate-300 dark:border-emerald-500/20'
          }`}
        >
          {approval.status.toUpperCase()}
        </span>
      </div>

      <div className="p-4 space-y-3">
        <div className="p-3 rounded-xl bg-slate-900 dark:bg-[#030504] border border-slate-700 dark:border-emerald-500/25 font-mono text-xs text-emerald-300 select-all break-all">
          {approval.commandPreview}
        </div>

        <div className="flex items-start gap-2 text-[11.5px] text-amber-800 dark:text-red-200 bg-amber-50 dark:bg-red-950/50 border border-amber-300 dark:border-red-500/45 rounded-xl px-3 py-2">
          <AlertTriangle className="w-4 h-4 text-amber-600 dark:text-red-400 shrink-0 mt-0.5" />
          <span>{approval.riskReason}</span>
        </div>

        {isPending ? (
          <div className="flex items-center gap-2 pt-0.5">
            <button
              type="button"
              disabled={isResolving}
              onClick={() => onResolve('approved')}
              className="h-8 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 dark:bg-emerald-500 dark:hover:bg-emerald-400 text-white dark:text-slate-950 font-semibold text-xs flex items-center gap-1.5 transition disabled:opacity-50"
            >
              {isResolving ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Check className="w-3.5 h-3.5" />
              )}
              <span>{isResolving ? 'Executing...' : 'Approve & Run'}</span>
            </button>
            <button
              type="button"
              disabled={isResolving}
              onClick={() => onResolve('rejected')}
              className="h-8 px-3.5 rounded-lg bg-white dark:bg-black/60 hover:bg-red-50 dark:hover:bg-red-950/60 border border-slate-300 dark:border-emerald-500/25 hover:border-red-400 text-slate-700 dark:text-emerald-200/80 hover:text-red-600 dark:hover:text-red-200 text-xs font-medium transition disabled:opacity-50"
            >
              Reject
            </button>
            <button
              type="button"
              onClick={() =>
                onOpenInBench(String(approval.args.program), String(approval.args.line))
              }
              className="h-8 px-3 text-xs font-medium text-emerald-700 dark:text-emerald-300 hover:underline"
            >
              Open in tool bench
            </button>
          </div>
        ) : (
          approval.resultSummary && (
            <div
              className={`rounded-xl p-3 text-xs border ${
                isApproved
                  ? 'bg-emerald-50 dark:bg-emerald-950/60 border-emerald-200 dark:border-emerald-500/40 text-emerald-800 dark:text-emerald-200'
                  : 'bg-slate-100 dark:bg-black/60 border-slate-200 dark:border-emerald-500/20 text-slate-600 dark:text-emerald-300/75'
              }`}
            >
              {approval.resultSummary}
            </div>
          )
        )}
      </div>
    </div>
  );
}
