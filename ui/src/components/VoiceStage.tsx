import { AudioLines, Check, CheckCircle2, ChevronDown, Headphones, Mic, MicOff, Moon, RotateCcw, Square, Sun, Volume2, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ParticleSphere, type SphereState } from '../orb/ParticleSphere';
import type { VoiceOrbState } from '../orb/VoiceOrb';
import type { ThemeMode } from '../types';
import type { Mood } from '../voice/mood';
import { SubtitleLines } from './Subtitles';
import './voiceScreen.css';

export type StageMode = 'hidden' | 'takeover' | 'dock';

export interface StageTask {
  id: string;
  label: string;
  detail?: string;
  /** 0 to 1, when known. */
  progress?: number;
  waiting?: boolean;
}

interface VoiceStageProps {
  mode: StageMode;
  state: VoiceOrbState;
  caption: string;
  theme: ThemeMode;
  onToggleTheme: () => void;
  tasks: StageTask[];
  /** What was just heard. */
  transcript?: string;
  /** What is being said aloud. */
  said?: string;
  onStop: () => void;
  onEndVoice: () => void;
  onStartVoice: () => void;
  /** Whether speaking over the assistant interrupts it. Only sensible with headphones. */
  bargeIn?: boolean;
  /** Room speakers: take its own voice out of the microphone so you can talk over it. */
  echoCancel?: boolean;
  onAudioMode?: (mode: 'headphones' | 'speakers') => void;
  /** The microphone in use, the ones there are, and the one you chose (empty: automatic). */
  mic?: string;
  mics?: { name: string; label: string }[];
  chosenMic?: string;
  onPickMic?: (name: string) => void;
  onListMics?: () => void;
  muted?: boolean;
  onToggleMute?: () => void;
  /** How the last sentence feels. The design's sphere keeps its own colours. */
  mood?: Mood;
  /** Width of whatever else is docked to the right edge (the tools panel),
   * so this card sits to its left instead of covering it. */
  dockOffsetRight?: number;
}

const ORB = 380;
const TITLE_BAR = 36;
const DOCK_W = 348;
const EASE = 'cubic-bezier(0.22, 1, 0.36, 1)';

const SUBLINES: Record<SphereState, string> = {
  connecting: 'Calibrating acoustic environment & audio stream',
  listening: 'Speak naturally — interrupt anytime',
  speaking: 'Assistant is responding to your request',
};

/**
 * One sphere, two places. While you talk with it, it fills the window as the
 * voice screen. While tools or agents are working it moves into a card in the
 * top right and the app is usable again.
 */
export function VoiceStage({
  mode, state, caption, theme, onToggleTheme, tasks, transcript, said, onStop, onEndVoice, onStartVoice,
  bargeIn, echoCancel, onAudioMode, mic, mics = [], chosenMic = '', onPickMic, onListMics, muted = false, onToggleMute, dockOffsetRight = 0,
}: VoiceStageProps) {
  const [win, setWin] = useState({ w: window.innerWidth, h: window.innerHeight });
  useEffect(() => {
    const onResize = () => setWin({ w: window.innerWidth, h: window.innerHeight });
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const takeover = mode === 'takeover';
  const dark = theme === 'dark';
  const look = `vs${dark ? ' vs-dark' : ''}`;
  const sphere: SphereState = state === 'speaking' ? 'speaking' : state === 'listening' || state === 'idle' ? 'listening' : 'connecting';

  const [menu, setMenu] = useState(false);
  const [ended, setEnded] = useState(false);
  const [toast, setToast] = useState('');
  const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const showToast = (text: string) => {
    if (toastTimer.current) clearTimeout(toastTimer.current);
    setToast(text);
    toastTimer.current = setTimeout(() => setToast(''), 2400);
  };
  useEffect(() => {
    if (!takeover) setMenu(false);
    // Ended and gone to the side card (a tool is still working): no card later, out of nowhere.
    if (takeover || mode === 'dock') setEnded(false);
    // The screen has no text fields: a message box left focused behind it would swallow M and T.
    if (takeover && document.activeElement instanceof HTMLElement) document.activeElement.blur();
  }, [takeover, mode]);

  // The sphere glides only between the full screen and the side card, not when the page shifts.
  const [moving, setMoving] = useState(false);
  const was = useRef(takeover);
  useLayoutEffect(() => {
    if (was.current === takeover) return;
    was.current = takeover;
    setMoving(true);
    const timer = setTimeout(() => setMoving(false), 700);
    return () => clearTimeout(timer);
  }, [takeover]);

  const end = () => {
    setEnded(true);
    onEndVoice();
  };
  const theTheme = () => {
    onToggleTheme();
    showToast(dark ? 'Light mode enabled' : 'Luminous dark mode enabled');
  };
  const audio = (next: 'headphones' | 'speakers') => {
    onAudioMode?.(next);
    showToast(next === 'headphones' ? 'Headphone mode: instant interruption enabled' : 'Speaker echo filter queued for next turn');
  };

  // Esc ends, M mutes, T changes the theme: only while the voice screen is up.
  const keys = useRef({ end, theTheme, onToggleMute, menu });
  keys.current = { end, theTheme, onToggleMute, menu };
  useEffect(() => {
    if (!takeover) return;
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && e.target.closest('input, textarea, select, [contenteditable]');
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
      if (e.key === 'Escape') {
        e.stopPropagation(); // handled here, once
        // With the list open, Esc closes the list and nothing else.
        if (keys.current.menu) {
          setMenu(false);
        } else keys.current.end();
      } else if (!typing && e.key.toLowerCase() === 'm') keys.current.onToggleMute?.();
      else if (!typing && e.key.toLowerCase() === 't') keys.current.theTheme();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [takeover]);
  useEffect(() => {
    if (!ended) return;
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && setEnded(false);
    // The press that ended the session must not also close this.
    const timer = setTimeout(() => window.addEventListener('keydown', onKey), 0);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('keydown', onKey);
    };
  }, [ended]);

  // The sphere sits where the screen leaves room for it, and flies to the card and back.
  const slot = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ x: window.innerWidth / 2, y: 260, size: ORB });
  // What is left once the rest of the design and the subtitles have their room.
  const slotSize = Math.round(Math.max(220, Math.min(ORB, win.h - TITLE_BAR - 585)));
  useLayoutEffect(() => {
    const measure = () => {
      const r = slot.current?.getBoundingClientRect();
      if (r && r.width) setPlace({ x: r.left + r.width / 2, y: r.top + r.height / 2, size: r.width });
    };
    measure();
    const watch = new ResizeObserver(measure);
    if (slot.current?.parentElement) watch.observe(slot.current.parentElement);
    const scroller = slot.current?.closest('[data-voice-scroll]');
    scroller?.addEventListener('scroll', measure);
    return () => {
      watch.disconnect();
      scroller?.removeEventListener('scroll', measure);
    };
  }, [takeover, win, transcript, said, slotSize]);

  if (mode === 'hidden') {
    if (!ended) return null;
    return (
      <div data-covers className={`${look} vs-ended`} onMouseDown={(e) => e.target === e.currentTarget && setEnded(false)}>
        <div role="dialog" aria-label="Voice session ended">
          <div className="vs-tile"><AudioLines size={24} /></div>
          <h2>Voice session ended</h2>
          <p>Audio stream disconnected cleanly. Ready whenever you want to talk again.</p>
          <button type="button" onClick={() => { setEnded(false); onStartVoice(); }}>
            <RotateCcw size={14} /> Start new voice session
          </button>
        </div>
      </div>
    );
  }

  // The card moves left of the tools panel, but never off the window.
  const offset = Math.max(0, Math.min(dockOffsetRight, win.w - DOCK_W - 32));
  // The sphere is drawn once at ORB px and moved and scaled.
  const target = takeover
    ? { x: place.x, y: place.y, s: place.size / ORB }
    : { x: win.w - offset - 16 - DOCK_W + 16 + 48, y: TITLE_BAR + 12 + 16 + 48, s: 96 / ORB };
  const micLabel = mics.find((m) => m.name === chosenMic)?.label ?? (mic || 'Automatic');
  const speaking = sphere === 'speaking' ? ' vs-speaking' : '';

  return (
    <>
      <div
        aria-hidden
        data-covers={takeover || undefined}
        className={`${look} vs-backdrop${speaking} fixed left-0 right-0 bottom-0 z-40`}
        style={{ top: TITLE_BAR, opacity: takeover ? 1 : 0, pointerEvents: takeover ? 'auto' : 'none' }}
      />

      {takeover && (
        <div data-voice-scroll className={`${look} fixed left-0 right-0 bottom-0 z-40 overflow-y-auto`} style={{ top: TITLE_BAR }}>
          <div className="min-h-full flex flex-col items-center px-4 pt-5 pb-5 text-center">
            <div className="self-start vs-top">
              <div className="vs-session">
                <span className={`vs-dot vs-dot-${sphere}`} />
                Voice session
              </div>
              <button type="button" className="vs-pill vs-theme" aria-label="Toggle dark mode" aria-pressed={dark} title="Toggle theme (T)" onClick={theTheme}>
                <span className="vs-thumb" />
                <span className="vs-icon"><Sun size={14} /></span>
                <span className="vs-icon"><Moon size={14} /></span>
              </button>
            </div>

            <div className="flex-1 w-full flex flex-col items-center justify-center">
              <div ref={slot} className="vs-sphere mb-1" style={{ width: slotSize, height: slotSize }}>
                <div className={`vs-halo${speaking}`} />
              </div>

              <div className="mb-5 max-w-md" aria-live="polite">
                <h1 className="vs-headline">{muted ? 'Microphone muted' : caption}</h1>
                <p className="vs-subline">
                  {muted ? 'Unmute to resume voice conversation' : sphere === 'listening' && !bargeIn ? 'Speak naturally' : state === 'thinking' ? 'Working out an answer' : SUBLINES[sphere]}
                </p>
              </div>

              {/* Always the same height, so nothing moves when words appear and go. */}
              <div className="w-full max-w-2xl h-[88px] mb-3 overflow-hidden">
                <SubtitleLines heard={transcript} said={said} short />
              </div>

              <div className="relative mb-6 max-w-full" onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setMenu(false)}>
                <button type="button" className="vs-pill vs-mic" aria-haspopup="true" aria-expanded={menu} onClick={(e) => { e.currentTarget.focus(); if (!menu) onListMics?.(); setMenu((v) => !v); }}>
                  <span className={`vs-badge${muted ? ' vs-muted' : ''}`}>{muted ? <MicOff size={12} /> : <Mic size={12} />}</span>
                  <span className="vs-micname"><b>Mic:</b>{micLabel}</span>
                  <span className={`vs-bars${muted ? ' vs-muted' : ''}`} aria-hidden="true"><i /><i /><i /></span>
                  <ChevronDown size={12} style={{ color: 'var(--faint)', transform: menu ? 'rotate(180deg)' : undefined, transition: 'transform 0.2s' }} />
                </button>
                {menu && (
                  <div className="vs-menu" role="menu">
                    <h4>Select input device</h4>
                    {[{ name: '', label: 'Automatic (headset first)' }, ...mics].map((m) => (
                      <button
                        key={m.name}
                        type="button"
                        role="menuitemradio"
                        aria-checked={chosenMic === m.name}
                        onClick={() => {
                          setMenu(false);
                          onPickMic?.(m.name);
                          showToast(`Switched mic to ${m.label}`);
                        }}
                      >
                        <span className="truncate">{m.label}</span>
                        {chosenMic === m.name && <Check size={14} />}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="vs-panel vs-modes mb-7" role="radiogroup" aria-label="Audio output mode">
                <button type="button" role="radio" aria-checked={!echoCancel && !!bargeIn} className="vs-mode" onClick={() => audio('headphones')}>
                  <span><span className="vs-tile"><Headphones size={18} /></span><span className="vs-radio" /></span>
                  <strong>Using headphones</strong>
                  <small>Let me interrupt naturally</small>
                </button>
                <button type="button" role="radio" aria-checked={!!echoCancel} className="vs-mode" onClick={() => audio('speakers')}>
                  <span><span className="vs-tile"><Volume2 size={18} /></span><span className="vs-radio" /></span>
                  <strong>Using speakers</strong>
                  <small>Filter echo on next turn</small>
                </button>
              </div>

              <div className="flex items-center justify-center gap-3">
                <button type="button" className="vs-pill vs-mute" aria-pressed={muted} onClick={onToggleMute}>
                  {muted ? <MicOff size={16} /> : <Mic size={16} />}
                  {muted ? 'Muted' : 'Mute'}
                </button>
                <button type="button" className="vs-end" onClick={end}>
                  <X size={14} /> End voice <kbd>Esc</kbd>
                </button>
              </div>
            </div>

            <p className="vs-footer mt-5">
              Press <kbd>Esc</kbd> to end · <kbd>M</kbd> to mute · <kbd>T</kbd> for theme
            </p>
          </div>
        </div>
      )}

      {/* The sphere itself. */}
      <div
        className={`${look} vs-sphere-hit fixed z-50`}
        style={{
          left: 0,
          top: 0,
          width: ORB,
          height: ORB,
          transform: `translate(${target.x - ORB / 2}px, ${target.y - ORB / 2}px) scale(${target.s})`,
          // The title bar stays clear: only the dots' own square takes the pointer.
          pointerEvents: takeover ? 'auto' : 'none',
          transition: moving ? `transform 650ms ${EASE}` : 'none',
          willChange: 'transform',
        }}
      >
        <ParticleSphere state={sphere} muted={muted} dark={dark} size={ORB} />
        {takeover && <div className="vs-hint" style={{ left: 0, right: 0, textAlign: 'center' }}>Drag to rotate sphere</div>}
      </div>

      {toast && takeover && (
        <div role="status" className={`${look} vs-toast`}>
          <CheckCircle2 size={14} /> {toast}
        </div>
      )}

      {/* The side card: what is going on while it works. */}
      <aside
        data-covers={!takeover || undefined}
        aria-live="polite"
        aria-label="What the agents are doing"
        className="fixed z-40 rounded-2xl border border-slate-200 dark:border-white/12 bg-white dark:bg-[#0f1513] shadow-2xl transition-opacity duration-500"
        style={{
          top: TITLE_BAR + 12,
          right: 16 + offset,
          width: DOCK_W,
          opacity: takeover ? 0 : 1,
          pointerEvents: takeover ? 'none' : 'auto',
        }}
      >
        <div className="pl-[112px] pr-3 pt-4 pb-3 min-h-[112px] flex flex-col justify-center">
          <div className="text-[13.5px] font-semibold text-slate-900 dark:text-slate-100">Working on it</div>
          <div className="text-[12px] text-slate-500 dark:text-slate-400 truncate">{caption}</div>
        </div>
        <ul className="px-3 pb-3 space-y-1.5 max-h-72 overflow-y-auto">
          {tasks.map((t) => (
            <li key={t.id} className="rounded-lg bg-slate-50 dark:bg-white/5 px-2.5 py-2">
              <div className="flex items-center gap-2">
                <span className={`w-1.5 h-1.5 rounded-full shrink-0 ${t.waiting ? 'bg-amber-500' : 'bg-emerald-500 animate-pulse'}`} />
                <span className="text-[12px] font-medium text-slate-800 dark:text-slate-100 truncate">{t.label}</span>
              </div>
              {t.detail && (
                <div className="mt-0.5 pl-3.5 font-mono text-[10.5px] text-slate-500 dark:text-slate-400 truncate">{t.detail}</div>
              )}
              {t.progress != null && (
                <div className="mt-1.5 ml-3.5 h-1 rounded-full bg-slate-200 dark:bg-white/10 overflow-hidden">
                  <div className="h-full bg-emerald-500 transition-all" style={{ width: `${Math.round(t.progress * 100)}%` }} />
                </div>
              )}
            </li>
          ))}
        </ul>
        <div className="px-3 pb-3">
          <button
            type="button"
            onClick={onStop}
            className="w-full h-8 rounded-lg border border-slate-300 dark:border-white/15 hover:border-red-400 hover:text-red-500 text-xs font-medium text-slate-700 dark:text-slate-200 flex items-center justify-center gap-1.5 transition"
          >
            <Square className="w-3 h-3 fill-current" /> Stop
          </button>
        </div>
      </aside>
    </>
  );
}
