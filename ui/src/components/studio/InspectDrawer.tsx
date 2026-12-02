import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Challenge } from '../../types';
import { absolute, samePage } from './inspect';
import { button, faint, primary } from './ui';

interface Props {
  challenge: Challenge;
  /** The address the browser shows, or the target. Empty when there is neither. */
  address: string;
  fetching: boolean;
  onInspect: (url: string) => void;
  onOpen: (url: string) => void;
  onClose: () => void;
}

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="space-y-1">
      <div className="text-[10.5px] font-mono font-semibold uppercase tracking-wider text-slate-500">{title}</div>
      {children}
    </div>
  );
}

const mono = 'font-mono text-[11px] whitespace-pre-wrap [overflow-wrap:anywhere] select-text';

/** What the page's source and headers give away, under the page itself. */
export function InspectDrawer({ challenge, address, fetching, onInspect, onOpen, onClose }: Props) {
  const facts = challenge.webPreview;
  const has = !!facts.statusCode;
  const current = has && !!address && samePage(facts.url, address);
  return (
    <section aria-label="Inspect" className="h-[45%] min-h-[150px] shrink-0 flex flex-col border-t border-slate-200 dark:border-white/10">
      <div className="shrink-0 h-9 px-3 flex items-center gap-2">
        <span className="text-xs font-semibold text-slate-900 dark:text-slate-100">Inspect</span>
        <button type="button" className={`${current ? button : primary} h-6 ml-auto`} disabled={!address || fetching} onClick={() => onInspect(address)}>
          {fetching ? 'Fetching…' : current ? 'Fetch again' : 'Inspect this address'}
        </button>
        <button type="button" onClick={onClose} aria-label="Close Inspect" title="Close" className="h-6 w-6 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/10">
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
      <div className="flex-1 min-h-0 overflow-y-auto px-3 pb-4 space-y-3 text-slate-800 dark:text-slate-200">
        <p className={faint}>
          Fetches the address on its own, without the cookies of the page above. It is checked against the scope and recorded.
        </p>
        {has && (
          <>
            <div className={mono}>
              {facts.statusText}
              {'\n'}
              <span className="text-slate-500">{facts.url}{facts.title ? ` · ${facts.title}` : ''} · {facts.lastScannedAt}</span>
              {!current && address && <span className="block text-amber-700 dark:text-amber-300">These facts are for that address, not the one above.</span>}
            </div>
            <Block title={`Forms (${facts.forms.length})`}>
              {facts.forms.map((f, i) => (
                <div key={i} className={mono}>
                  {f.method} {f.action || '(same page)'} · fields: {f.inputs.join(', ') || 'none'}
                </div>
              ))}
            </Block>
            <Block title={`Comments (${facts.htmlComments.length})`}>
              {facts.htmlComments.map((c, i) => <div key={i} className={mono}>{c}</div>)}
            </Block>
            <Block title={`Links (${facts.endpoints.length})`}>
              {facts.endpoints.slice(0, 60).map((link) => {
                const url = absolute(link, facts.url);
                return url ? (
                  <button key={link} type="button" onClick={() => onOpen(url)} className={`${mono} block text-left underline text-emerald-700 dark:text-emerald-300`}>
                    {link}
                  </button>
                ) : (
                  <div key={link} className={mono}>{link}</div>
                );
              })}
            </Block>
            <Block title="Response headers">
              <div className={mono}>{facts.headers}</div>
            </Block>
          </>
        )}
      </div>
    </section>
  );
}
