import { VoiceOrb, type VoiceOrbState } from '../orb/VoiceOrb';
import type { RefObject } from 'react';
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
 * The assistant's face: a small orb plus a one-line caption. Purely
 * presentational; ChatCommandPane decides which state it is in.
 */
export function AssistantPresence({
  state,
  caption,
  level,
  theme,
}: {
  state: VoiceOrbState;
  /** Overrides the default caption for the state. */
  caption?: string;
  level: RefObject<number>;
  theme: ThemeMode;
}) {
  const dark = theme === 'dark';
  return (
    <div className="relative z-10 shrink-0 flex items-center gap-3 px-4 py-2 border-b border-slate-200/70 dark:border-emerald-500/10">
      <VoiceOrb
        state={state}
        size={64}
        inputLevel={level}
        outputLevel={level}
        color={dark ? '#6ee7b7' : '#047857'}
        colorTo={dark ? '#7dd3fc' : '#0369a1'}
        fadeTo={dark ? '#000000' : '#ffffff'}
      />
      <div className="min-w-0">
        <div className="text-[12.5px] font-semibold text-slate-800 dark:text-emerald-50 truncate">
          {caption ?? CAPTION[state]}
        </div>
        <div className="text-[10.5px] font-mono text-slate-500 dark:text-emerald-400/60">CTFDeck Agent</div>
      </div>
    </div>
  );
}
