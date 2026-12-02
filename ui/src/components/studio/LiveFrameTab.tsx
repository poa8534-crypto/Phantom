import { ExternalLink, RotateCw } from 'lucide-react';
import { useState } from 'react';
import type { Challenge } from '../../types';

interface LiveFrameTabProps {
  challenge: Challenge;
}

/**
 * The target, actually rendered, the same way a browser would show it: for
 * reading a page at a glance, clicking around, or just seeing what a payload
 * did. Read-only to CTFDeck itself — nothing here is checked or recorded;
 * use "Request lab" or the agents for anything that needs to be.
 */
export function LiveFrameTab({ challenge }: LiveFrameTabProps) {
  const [url, setUrl] = useState(challenge.targetUrl);
  const [shown, setShown] = useState(challenge.targetUrl);
  const [loadKey, setLoadKey] = useState(0);

  if (!challenge.targetUrl) {
    return (
      <div className="flex-1 flex items-center justify-center p-6 text-center text-[12.5px] text-slate-500 dark:text-slate-400">
        This challenge has no target URL yet. Set one (the pencil icon, top left) to see it here.
      </div>
    );
  }

  const go = (next: string) => {
    if (!next.trim()) return;
    setShown(next.trim());
    setLoadKey((k) => k + 1);
  };

  return (
    <div className="flex-1 flex flex-col min-h-0 p-4 pb-14 gap-3">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          go(url);
        }}
        className="h-10 px-3 rounded-xl bg-slate-50 dark:bg-white/5 border border-slate-200 dark:border-white/10 flex items-center gap-2 shrink-0"
      >
        <input
          type="text"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          aria-label="Address"
          className="flex-1 bg-transparent text-[12px] font-mono text-slate-800 dark:text-slate-200 focus:outline-none truncate"
        />
        <button type="button" onClick={() => go(url)} title="Reload" className="w-7 h-7 rounded-lg flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8">
          <RotateCw className="w-3.5 h-3.5" />
        </button>
        <a href={shown} target="_blank" rel="noreferrer" title="Open in your own browser" className="w-7 h-7 rounded-lg flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8">
          <ExternalLink className="w-3.5 h-3.5" />
        </a>
      </form>
      <div className="flex-1 min-h-0 rounded-xl border border-slate-200 dark:border-white/10 overflow-hidden bg-white">
        {shown ? (
          <iframe
            key={loadKey}
            src={shown}
            title="Live target view"
            className="w-full h-full"
            sandbox="allow-scripts allow-forms allow-same-origin allow-popups allow-modals"
          />
        ) : (
          <div className="h-full flex items-center justify-center text-[12.5px] text-slate-400">Type an address above.</div>
        )}
      </div>
      <p className="text-[11px] text-slate-400 dark:text-slate-500 shrink-0">
        A blank frame usually means the site refuses to be shown this way (it sends its own instruction not
        to be framed); open it in your own browser instead.
      </p>
    </div>
  );
}
