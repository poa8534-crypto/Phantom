import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef, useState } from 'react';
import { VoiceOrb } from '../orb/VoiceOrb';
import type { OverlayState } from '../voice/overlay';
import type { VoiceEvent } from '../voice/client';

/** The floating window: just the orb and what it is doing, on a transparent background. */
export function OverlayApp() {
  const [st, setSt] = useState<OverlayState>({ state: 'listening', caption: 'Listening…' });
  const phase = useRef<OverlayState['state']>('listening');
  const level = useRef(0);
  phase.current = st.state;

  useEffect(() => {
    document.documentElement.classList.add('dark');
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const stops = [
      listen<OverlayState>('overlay-state', (e) => setSt(e.payload)),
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
    <div className="h-screen w-screen flex items-end justify-center p-2 select-none">
      <div className="w-[340px] rounded-3xl bg-[#0a0e0d]/95 border border-white/10 shadow-2xl px-5 pt-3 pb-4 flex flex-col items-center gap-1.5">
        <VoiceOrb
          state={st.state}
          size={150}
          inputLevel={level}
          outputLevel={level}
          color="#6ee7b7"
          colorTo="#7dd3fc"
          fadeTo="#0a0e0d"
        />
        <div className="text-[15px] font-medium text-slate-100 text-center">{st.caption}</div>
        {st.text && <p className="text-[12.5px] leading-snug text-slate-400 text-center line-clamp-2">{st.text}</p>}
      </div>
    </div>
  );
}
