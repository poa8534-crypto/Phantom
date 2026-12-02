import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef, useState } from 'react';
import { VoiceOrb } from '../orb/VoiceOrb';
import { SubtitleLines } from './Subtitles';
import type { OverlayState } from '../voice/overlay';
import type { VoiceEvent } from '../voice/client';
import { TINT } from '../voice/mood';

/** The floating window: the orb with subtitles below it, on a see-through background. It rises in and fades out. */
export function OverlayApp() {
  const [st, setSt] = useState<OverlayState>({ state: 'listening', caption: '' });
  // Hidden until the first message, so it can rise into view instead of appearing all at once.
  const [shown, setShown] = useState(false);
  const phase = useRef<OverlayState['state']>('listening');
  const level = useRef(0);
  phase.current = st.state;

  useEffect(() => {
    document.documentElement.classList.add('dark');
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const stops = [
      listen<OverlayState>('overlay-state', (e) => {
        setSt(e.payload);
        // A moment at the hidden position first, so the move is seen. A timer, not an animation frame:
        // a window that has only just been shown may not be drawing yet.
        const visible = e.payload.visible !== false;
        // A window that was hidden may not have told the page it is visible again; the orb restarts on this.
        if (visible) document.dispatchEvent(new Event('visibilitychange'));
        setTimeout(() => setShown(visible), visible ? 60 : 0);
      }),
      // Loudness goes straight from the worker: the microphone while you talk, the voice while it talks.
      listen<VoiceEvent>('voice', (e) => {
        const v = e.payload;
        if (v.event === 'level' && phase.current !== 'speaking') level.current = v.level;
        if (v.event === 'speech_level' && phase.current === 'speaking') level.current = v.level;
      }),
    ];
    return () => {
      stops.forEach((s) => s.then((f) => f()));
    };
  }, []);

  return (
    <div className="h-screen w-screen flex flex-col items-center justify-end select-none overflow-hidden px-3 pb-2">
      <div
        style={{
          opacity: shown ? 1 : 0,
          transform: shown ? 'translateY(0) scale(1)' : 'translateY(70px) scale(0.82)',
          transition: shown
            ? 'opacity 420ms ease-out, transform 640ms cubic-bezier(0.2, 0.9, 0.25, 1.12)'
            : 'opacity 300ms ease-in, transform 360ms ease-in',
          willChange: 'transform, opacity',
        }}
      >
        <VoiceOrb
          state={st.state}
          size={240}
          inputLevel={level}
          outputLevel={level}
          color={TINT[st.mood ?? 'calm'][0]}
          colorTo={TINT[st.mood ?? 'calm'][1]}
          transparent
        />
      </div>
      {shown && (
        <div className="w-full">
          <SubtitleLines heard={st.heard} said={st.said} />
        </div>
      )}
    </div>
  );
}
