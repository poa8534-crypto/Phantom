import { createRoot } from 'react-dom/client';
import { useRef, useEffect } from 'react';
import { VoiceOrb, type VoiceOrbState, type OrbBands } from './VoiceOrb';

const STATES: VoiceOrbState[] = ['disconnected','connecting','pre-connect-buffering','initializing','idle','listening','thinking','speaking','failed'];

function Demo({ state }: { state: VoiceOrbState }) {
  const lvl = useRef(0);
  const bands = useRef<OrbBands>({ low: 0, mid: 0, high: 0 });
  useEffect(() => {
    let raf = 0;
    const tick = (t: number) => {
      const s = t / 1000;
      lvl.current = Math.max(0, 0.5 + 0.35 * Math.sin(s * 5.3) * Math.sin(s * 1.7) + 0.15 * Math.sin(s * 13));
      bands.current = { low: lvl.current, mid: Math.abs(Math.sin(s * 7)) * 0.7, high: Math.abs(Math.sin(s * 11)) * 0.4 };
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);
  return (
    <div className="c">
      <VoiceOrb state={state} size={160} color="#bcd6ff" colorTo="#c9a7ff"
        inputLevel={lvl} outputLevel={lvl} inputBands={bands} outputBands={bands} />
      <span>{state}</span>
    </div>
  );
}
createRoot(document.getElementById('root')!).render(<>{STATES.map((s) => <Demo key={s} state={s} />)}</>);
