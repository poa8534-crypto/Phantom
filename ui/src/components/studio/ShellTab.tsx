import { FitAddon } from '@xterm/addon-fit';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../../api';
import type { Challenge } from '../../types';
import { button, faint } from './ui';

interface Session {
  term: number;
  name: string;
}

const bytes = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

/** One live terminal. It reads in short waits until closed or hidden. */
function View({ term, onGone }: { term: number; onGone: () => void }) {
  const holder = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const screen = new Terminal({ fontFamily: '"JetBrains Mono", monospace', fontSize: 12, scrollback: 5000, theme: { background: '#030504' } });
    const fit = new FitAddon();
    screen.loadAddon(fit);
    screen.open(holder.current!);
    let alive = true;
    // Keystrokes are sent one request at a time, so they stay in order.
    let sending = Promise.resolve();
    screen.onData((data) => {
      sending = sending.then(() => api.term<void>('term_write', { term, data })).catch(() => {});
    });
    const resize = () => {
      // Hidden (another tab is shown): there is no size to fit.
      if (!holder.current?.clientWidth || !holder.current.clientHeight) return;
      fit.fit();
      api.term('term_resize', { term, columns: screen.cols, rows: screen.rows }).catch(() => {});
    };
    const observer = new ResizeObserver(resize);
    observer.observe(holder.current!);
    resize();
    screen.focus();
    (async () => {
      while (alive) {
        try {
          const out = await api.term<{ data: string; closed: boolean }>('term_read', { term });
          if (!alive) {
            break;
          }
          if (out.data) screen.write(bytes(out.data));
          if (out.closed) {
            screen.write('\r\n[ended]\r\n');
            break;
          }
        } catch (e) {
          if (alive) screen.write(`\r\n[${String(e)}]\r\n`);
          onGone();
          break;
        }
      }
    })();
    return () => {
      alive = false;
      observer.disconnect();
      screen.dispose();
    };
  }, [term]);
  return <div ref={holder} className="h-full w-full" />;
}

export function ShellTab({ challenge, onToast }: { challenge: Challenge; onToast: (m: string) => void }) {
  const [sessions, setSessions] = useState<Session[]>([]);
  const [active, setActive] = useState<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const list = await api.term<Session[]>('term_list', { id: challenge.id });
      setSessions(list);
      setActive((now) => (list.some((s) => s.term === now) ? now : (list[0]?.term ?? null)));
    } catch (e) {
      onToast(String(e));
    }
  }, [challenge.id]);

  // Sessions stay alive in the backend while other tabs or challenges are shown.
  useEffect(() => {
    setActive(null);
    refresh();
  }, [refresh]);

  const open = async (isolated: boolean) => {
    try {
      const made = await api.term<Session>('term_open', { id: challenge.id, isolated, columns: 100, rows: 30 });
      await refresh();
      setActive(made.term);
    } catch (e) {
      onToast(String(e));
    }
  };

  return (
    <div className="flex-1 flex flex-col min-h-0 p-4 pb-14 gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {sessions.map((s) => (
          <span key={s.term} className={`flex items-center rounded-lg border ${active === s.term ? 'border-emerald-500' : 'border-slate-200 dark:border-white/10'}`}>
            <button type="button" className="px-2.5 h-7 text-xs font-mono text-emerald-700 dark:text-emerald-300" onClick={() => setActive(s.term)}>
              {s.name}
            </button>
            <button type="button" aria-label={`Close ${s.name}`} className="px-2 h-7 text-xs text-red-500" onClick={() => api.term('term_close', { term: s.term }).then(refresh)}>
              ×
            </button>
          </span>
        ))}
        <button type="button" className={button} onClick={() => open(false)}>+ Terminal</button>
        <button type="button" className={button} onClick={() => open(true)}>+ Isolated</button>
      </div>
      <div className="flex-1 min-h-0 rounded-xl border border-slate-200 dark:border-white/10 bg-[#030504] p-2">
        {active === null ? (
          <div className={`${faint} p-3`}>
            Open a terminal for nc, gdb, pipes and anything interactive. It starts in this challenge's folder. What you
            type here is yours: it is not checked against the scope.
          </div>
        ) : (
          <View key={active} term={active} onGone={refresh} />
        )}
      </div>
    </div>
  );
}
