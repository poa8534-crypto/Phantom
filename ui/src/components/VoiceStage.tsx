import { Square, X } from 'lucide-react';
import { SubtitleLines } from './Subtitles';
import { useEffect, useState, type RefObject } from 'react';
import { VoiceOrb, type VoiceOrbState } from '../orb/VoiceOrb';
import type { ThemeMode } from '../types';
import { TINT, type Mood } from '../voice/mood';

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
  level: RefObject<number>;
  theme: ThemeMode;
  tasks: StageTask[];
  /** What was just heard. */
  transcript?: string;
  /** What is being said aloud. */
  said?: string;
  onStop: () => void;
  onEndVoice: () => void;
  /** Whether speaking over the assistant interrupts it. Only sensible with headphones. */
  bargeIn?: boolean;
  onBargeIn?: (on: boolean) => void;
  /** Room speakers: take its own voice out of the microphone so you can talk over it. */
  echoCancel?: boolean;
  onEchoCancel?: (on: boolean) => void;
  /** The microphone in use, so a wrong one is easy to spot. */
  mic?: string;
  /** How the last sentence feels: the orb's colour follows it. */
  mood?: Mood;
  /** Width of whatever else is docked to the right edge (the tools panel),
   * so this card sits to its left instead of covering it. */
  dockOffsetRight?: number;
}

const ORB = 320;
const TITLE_BAR = 36;
const DOCK_W = 348;
const EASE = 'cubic-bezier(0.22, 1, 0.36, 1)';

/**
 * One orb, two places. While you talk with it, it fills the window over a
 * blurred background. While agents work, it glides to a card at the side and
 * says what is going on.
 */
export function VoiceStage({ mode, state, caption, level, theme, tasks, transcript, said, onStop, onEndVoice, bargeIn, onBargeIn, echoCancel, onEchoCancel, mic, mood = 'calm', dockOffsetRight = 0 }: VoiceStageProps) {
  const [win, setWin] = useState({ w: window.innerWidth, h: window.innerHeight });
  useEffect(() => {
    const onResize = () => setWin({ w: window.innerWidth, h: window.innerHeight });
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  // Esc ends the voice session when the orb has the whole screen.
  useEffect(() => {
    if (mode !== 'takeover') return;
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onEndVoice();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [mode, onEndVoice]);

  if (mode === 'hidden') return null;

  const takeover = mode === 'takeover';
  // The card moves left of the tools panel, but never off the window.
  const offset = Math.max(0, Math.min(dockOffsetRight, win.w - DOCK_W - 32));
  // The orb is drawn once at ORB px and moved and scaled, never redrawn at a new size.
  const target = takeover
    ? { x: win.w / 2, y: TITLE_BAR + (win.h - TITLE_BAR) / 2 - 40, s: 1 }
    : { x: win.w - offset - 16 - DOCK_W + 16 + 48, y: TITLE_BAR + 12 + 16 + 48, s: 0.3 };
  const dark = theme === 'dark';

  return (
    <>
      {/* The blurred backdrop. It is the one place a real blur is used. */}
      <div
        aria-hidden
        data-covers={takeover || undefined}
        className="allow-blur fixed left-0 right-0 bottom-0 z-40 transition-opacity duration-500"
        style={{
          top: TITLE_BAR,
          opacity: takeover ? 1 : 0,
          pointerEvents: takeover ? 'auto' : 'none',
          background: dark ? 'rgba(6, 9, 8, 0.62)' : 'rgba(248, 250, 252, 0.7)',
          backdropFilter: 'blur(16px)',
          WebkitBackdropFilter: 'blur(16px)',
        }}
      />

      {/* The orb itself. */}
      <div
        className="fixed z-50 pointer-events-none"
        style={{
          left: 0,
          top: 0,
          width: ORB,
          height: ORB,
          transform: `translate(${target.x - ORB / 2}px, ${target.y - ORB / 2}px) scale(${target.s})`,
          transition: `transform 650ms ${EASE}`,
          willChange: 'transform',
        }}
      >
        <VoiceOrb
          state={state}
          size={ORB}
          inputLevel={level}
          outputLevel={level}
          color={dark ? TINT[mood][0] : '#047857'}
          colorTo={dark ? TINT[mood][1] : '#0369a1'}
          fadeTo={dark ? '#0a0e0d' : '#f8fafc'}
        />
      </div>

      {/* Full-screen words under the orb. */}
      <div
        className="fixed left-0 right-0 z-50 flex flex-col items-center gap-3 px-8 text-center transition-opacity duration-500"
        style={{
          top: target.y + ORB / 2 + 8,
          opacity: takeover ? 1 : 0,
          pointerEvents: takeover ? 'auto' : 'none',
        }}
      >
        <div className="text-[20px] font-medium text-slate-900 dark:text-slate-100">{caption}</div>
        <div className="w-full max-w-2xl">
          <SubtitleLines heard={transcript} said={said} />
        </div>
        {mic && <div className="text-[11.5px] font-mono text-slate-500 dark:text-slate-500">Microphone: {mic}</div>}
        {onBargeIn && (
          <label className="mt-1 flex items-center gap-2 text-[12px] text-slate-500 dark:text-slate-400 cursor-pointer select-none">
            <input type="checkbox" checked={!!bargeIn} onChange={(e) => onBargeIn(e.target.checked)} />
            I am wearing headphones: let me interrupt
          </label>
        )}
        {onEchoCancel && (
          <label className="flex items-center gap-2 text-[12px] text-slate-500 dark:text-slate-400 cursor-pointer select-none">
            <input type="checkbox" checked={!!echoCancel} onChange={(e) => onEchoCancel(e.target.checked)} />
            I am using speakers: take the echo out (takes effect next time it listens)
          </label>
        )}
        <button
          type="button"
          onClick={onEndVoice}
          className="mt-2 h-9 px-4 rounded-full border border-slate-300 dark:border-white/20 text-[12.5px] text-slate-700 dark:text-slate-200 hover:bg-slate-200/60 dark:hover:bg-white/8 flex items-center gap-2 transition"
        >
          <X className="w-3.5 h-3.5" /> End voice <span className="text-slate-400 font-mono text-[10.5px]">Esc</span>
        </button>
      </div>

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
