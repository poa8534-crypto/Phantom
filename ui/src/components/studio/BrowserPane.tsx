import { ArrowLeft, ArrowRight, ExternalLink, Globe, RotateCw, ScanSearch, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { browser, type PageState } from '../../browser/client';
import { covered } from '../../browser/cover';
import type { Challenge } from '../../types';
import { InspectDrawer } from './InspectDrawer';

/** An address asked for from outside the panel. `n` makes asking for the same one twice count. */
export interface OpenRequest {
  url: string;
  n: number;
}

// Kept outside the component: the page itself lives on while the panel is closed.
let pageOf = '';
let handled = 0;

const blank = (url: string) => url === '' || url === 'about:blank';

interface Props {
  challenge: Challenge;
  request: OpenRequest | null;
  onToast: (message: string) => void;
  fetching: boolean;
  onInspect: (url: string) => void;
}

/** A real browser. The box below is only a place holder: the page is drawn over it by the app. */
export function BrowserPane({ challenge, request, onToast, fetching, onInspect }: Props) {
  const [inspecting, setInspecting] = useState(false);
  const holder = useRef<HTMLDivElement>(null);
  const [page, setPage] = useState<PageState>({ url: '', title: '', loading: false, back: false, forward: false });
  const [address, setAddress] = useState('');
  const [editing, setEditing] = useState(false);
  const [open, setOpen] = useState(false);
  const [hidden, setHidden] = useState(false);
  // Where to go the next time the page is placed.
  const wanted = useRef<string | null>(null);
  const live = useRef(false);

  const go = (url: string) => {
    if (!url.trim()) return;
    if (live.current) {
      browser.go(url).catch((e) => onToast(String(e)));
    } else {
      wanted.current = url;
      setOpen(true);
    }
  };

  // Pick up a page already there, and go to this challenge's target when it belongs to another one.
  useEffect(() => {
    let gone = false;
    // Claimed now, not after the answer: the effect below would otherwise open it and the target replace it.
    const asked = request && request.n !== handled ? request : null;
    if (asked) handled = asked.n;
    browser
      .state()
      .then((state) => {
        if (gone) return;
        if (state) {
          live.current = true;
          setPage(state);
          setOpen(true);
        }
        const other = pageOf !== challenge.id;
        // Another challenge's page never stays up under this one's name.
        // A target such as `nc host 1337` is not a web page.
        // Nor is a target you have not confirmed loaded by itself.
        const open = ['verified', 'no-target', undefined].includes(challenge.verification?.state);
        const site = !open || /\s/.test(challenge.targetUrl.trim()) ? '' : challenge.targetUrl;
        const target = asked?.url ?? (other || !state ? site || (state && other ? 'about:blank' : '') : '');
        pageOf = challenge.id;
        if (target) go(target);
      })
      .catch((e) => onToast(String(e)));
    return () => {
      gone = true;
    };
  }, [challenge.id]);

  useEffect(() => {
    if (!request || request.n === handled) return;
    handled = request.n;
    go(request.url);
  }, [request]);

  useEffect(() => {
    const listeners = [browser.onState(setPage), browser.onNotice(onToast)];
    return () => {
      listeners.forEach((l) => l.then((stop) => stop()));
    };
  }, []);

  useEffect(() => {
    if (!editing) setAddress(blank(page.url) ? '' : page.url);
  }, [page.url, editing]);

  // Keep the native page over the box, and out of the way when something else needs the space.
  useEffect(() => {
    if (!open) return;
    let placed = '';
    let busy = false;
    const place = () => {
      const element = holder.current;
      if (!element || busy) return;
      const box = element.getBoundingClientRect();
      const visible = box.width >= 2 && box.height >= 2 && !covered(element);
      setHidden(box.width >= 2 && !visible);
      const next = visible ? [box.x, box.y, box.width, box.height].map(Math.round).join(',') : 'hidden';
      const url = visible ? wanted.current : null;
      if (next === placed && !url) return;
      busy = true;
      if (url) wanted.current = null;
      const done = visible
        ? browser.show(Math.round(box.x), Math.round(box.y), Math.round(box.width), Math.round(box.height), url).then(() => {
            live.current = true;
          })
        : browser.hide();
      done
        .then(() => {
          placed = next;
        })
        .catch((e) => {
          // Said once, not ten times a second.
          placed = next;
          onToast(String(e));
        })
        .finally(() => {
          busy = false;
        });
    };
    place();
    const timer = setInterval(place, 100);
    return () => {
      clearInterval(timer);
      browser.hide().catch(() => {});
    };
  }, [open]);

  const icon = 'h-7 w-7 shrink-0 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-white/8 disabled:opacity-30';

  return (
    <div className="flex-1 flex flex-col min-h-0">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          setEditing(false);
          go(address);
          (document.activeElement as HTMLElement | null)?.blur();
        }}
        className="shrink-0 h-10 px-2 flex items-center gap-1 border-b border-slate-200 dark:border-white/8"
      >
        <button type="button" className={icon} disabled={!page.back} title="Back" aria-label="Back" onClick={() => browser.nav('back')}>
          <ArrowLeft className="w-4 h-4" />
        </button>
        <button type="button" className={icon} disabled={!page.forward} title="Forward" aria-label="Forward" onClick={() => browser.nav('forward')}>
          <ArrowRight className="w-4 h-4" />
        </button>
        <button
          type="button"
          className={icon}
          disabled={!open}
          title={page.loading ? 'Stop loading' : 'Reload'}
          aria-label={page.loading ? 'Stop loading' : 'Reload'}
          onClick={() => browser.nav(page.loading ? 'stop' : 'reload')}
        >
          {page.loading ? <X className="w-4 h-4" /> : <RotateCw className="w-3.5 h-3.5" />}
        </button>
        <input
          value={address}
          onChange={(e) => {
            setEditing(true);
            setAddress(e.target.value);
          }}
          onFocus={(e) => e.target.select()}
          onBlur={() => setEditing(false)}
          aria-label="Address"
          placeholder="Type a web address"
          spellCheck={false}
          title={page.title}
          className="flex-1 min-w-0 h-7 px-2.5 rounded-lg bg-slate-100 dark:bg-white/5 border border-transparent focus:border-emerald-500 text-[12px] font-mono text-slate-800 dark:text-slate-200 focus:outline-none"
        />
        {challenge.targetUrl && (
          <button type="button" className={icon} title="Go to the target" aria-label="Go to the target" onClick={() => go(challenge.targetUrl)}>
            <Globe className="w-3.5 h-3.5" />
          </button>
        )}
        <button
          type="button"
          className={`${icon} ${inspecting ? 'bg-slate-200/80 dark:bg-white/10 text-emerald-600 dark:text-emerald-300' : ''}`}
          aria-pressed={inspecting}
          title="Inspect: headers, forms, comments, links"
          aria-label="Inspect"
          onClick={() => setInspecting((v) => !v)}
        >
          <ScanSearch className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          className={icon}
          disabled={blank(page.url)}
          title="Open outside, in your own browser"
          aria-label="Open in your own browser"
          onClick={() => browser.openExternal(page.url).catch((e) => onToast(String(e)))}
        >
          <ExternalLink className="w-3.5 h-3.5" />
        </button>
      </form>
      <div className={`h-0.5 shrink-0 ${page.loading ? 'bg-emerald-500 animate-pulse' : 'bg-transparent'}`} />
      <div ref={holder} className="flex-1 min-h-0 flex items-center justify-center p-6 text-center text-[12.5px] text-slate-400">
        {!open
          ? 'Type a web address above, or give this challenge a target (the pencil, top left). What you open here is yours: it is not checked against the scope.'
          : hidden
            ? 'The page is hidden while something is over it.'
            : ''}
      </div>
      {/* Below the page, not over it: the page is a native view and just gets shorter. */}
      {inspecting && (
        <InspectDrawer
          challenge={challenge}
          address={blank(page.url) ? (/^https?:\/\/\S+$/i.test(challenge.targetUrl) ? challenge.targetUrl : '') : page.url}
          fetching={fetching}
          onInspect={onInspect}
          onOpen={go}
          onClose={() => setInspecting(false)}
        />
      )}
    </div>
  );
}
