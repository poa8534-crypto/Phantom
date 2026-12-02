/** What she heard you say, and what she is saying, at the bottom of the window while the voice is on. */
export function Subtitles({ heard, said, on }: { heard: string; said: string; on: boolean }) {
  if (!on || (!heard && !said)) return null;
  return (
    <div aria-live="polite" className="pointer-events-none fixed bottom-24 left-1/2 -translate-x-1/2 z-40 w-[min(46rem,90vw)] space-y-1.5">
      {heard && (
        <p className="mx-auto w-fit max-w-full rounded-lg bg-slate-900/80 px-3 py-1.5 text-[13.5px] leading-snug text-slate-100 backdrop-blur">
          <span className="mr-2 text-[10.5px] font-mono uppercase tracking-wider text-sky-300">You</span>
          {heard}
        </p>
      )}
      {said && (
        <p className="mx-auto w-fit max-w-full rounded-lg bg-emerald-950/85 px-3 py-1.5 text-[14px] leading-snug text-emerald-50 backdrop-blur">
          <span className="mr-2 text-[10.5px] font-mono uppercase tracking-wider text-emerald-300">Phantom</span>
          {said}
        </p>
      )}
    </div>
  );
}
