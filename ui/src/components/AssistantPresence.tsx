import { VoiceOrb, type VoiceOrbState } from '../orb/VoiceOrb';
import type { ReactNode, RefObject } from 'react';
import type { ThemeMode } from '../types';

const CAPTION: Record<VoiceOrbState, string> = {
  'disconnected': 'Offline',
  'connecting': 'Waking the model…',
  'pre-connect-buffering': 'Getting ready…',
  'failed': 'Something went wrong',
  'initializing': 'Starting up…',
  'idle': 'Ready when you are',
  'listening': 'Listening…',
  'thinking': 'Thinking…',
  'speaking': 'Answering…',
};

/**
 * The assistant's face: the orb plus a one-line caption. Purely presentational;
 * ChatCommandPane decides which state it is in.
 *
 * `hero` is the large centred form for an empty chat; `strip` is the compact
 * bar above a conversation.
 */
export function AssistantPresence({
  state,
  caption,
  level,
  theme,
  variant = 'strip',
  size,
  children,
}: {
  state: VoiceOrbState;
  /** Overrides the default caption for the state. */
  caption?: string;
  level: RefObject<number>;
  theme: ThemeMode;
  variant?: 'strip' | 'hero';
  /** Orb size in pixels. Defaults: 150 (hero), 48 (strip). */
  size?: number;
  /** Shown under the caption in the hero form. */
  children?: ReactNode;
}) {
  const dark = theme === 'dark';
  const orb = (size: number) => (
    <VoiceOrb
      state={state}
      size={size}
      inputLevel={level}
      outputLevel={level}
      color={dark ? '#6ee7b7' : '#047857'}
      colorTo={dark ? '#7dd3fc' : '#0369a1'}
      fadeTo={dark ? '#0a0e0d' : '#f8fafc'}
    />
  );

  if (variant === 'hero') {
    return (
      <div className="flex flex-col items-center text-center gap-3 pt-10 pb-2">
        {orb(size ?? 150)}
        <div className={`${(size ?? 150) > 180 ? 'text-[24px]' : 'text-[15px]'} font-semibold text-slate-800 dark:text-slate-100`}>
          {caption ?? CAPTION[state]}
        </div>
        {children}
      </div>
    );
  }

  return (
    <div className="shrink-0 flex items-center gap-3 px-5 py-1.5 border-b border-slate-200/80 dark:border-white/6">
      {orb(size ?? 48)}
      <div className="min-w-0 text-[12.5px] font-medium text-slate-700 dark:text-slate-200 truncate">
        {caption ?? CAPTION[state]}
      </div>
    </div>
  );
}
