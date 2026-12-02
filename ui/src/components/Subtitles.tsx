/** What she heard you say, and what she is saying, one above the other. */
export function SubtitleLines({ heard, said, short }: { heard?: string; said?: string; short?: boolean }) {
  if (!heard && !said) return null;
  return (
    <div aria-live="polite" className="w-full space-y-1.5">
      {heard && (
        <p className={`mx-auto w-fit max-w-full rounded-lg bg-slate-900/85 px-3 py-1.5 text-[13.5px] leading-snug text-slate-100 ${short ? 'line-clamp-1' : 'line-clamp-3'}`}>
          <span className="mr-2 text-[10.5px] font-mono uppercase tracking-wider text-sky-300">You</span>
          {heard}
        </p>
      )}
      {said && (
        <p className={`mx-auto w-fit max-w-full rounded-lg bg-emerald-950/90 px-3 py-1.5 text-[14px] leading-snug text-emerald-50 ${short ? 'line-clamp-2' : 'line-clamp-4'}`}>
          <span className="mr-2 text-[10.5px] font-mono uppercase tracking-wider text-emerald-300">Phantom</span>
          {said}
        </p>
      )}
    </div>
  );
}

/**
 * The subtitles at the bottom of the window. While the voice screen fills the window it shows them
 * itself (it is drawn over everything here).
 */
export function Subtitles({ heard, said, on }: { heard: string; said: string; on: boolean }) {
  if (!on) return null;
  return (
    <div className="pointer-events-none fixed bottom-24 left-1/2 -translate-x-1/2 z-40 w-[min(46rem,90vw)]">
      <SubtitleLines heard={heard} said={said} />
    </div>
  );
}
