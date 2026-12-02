import { Copy, Mic, SlidersHorizontal, MicOff, Minus, PanelLeft, PanelRight, Square, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { LockButton } from '../auth/LockButton';

interface TitleBarProps {
  title: string;
  sidebarOpen: boolean;
  studioOpen: boolean;
  onToggleSidebar: () => void;
  onToggleStudio: () => void;
  barOpen: boolean;
  onToggleBar: () => void;
  /** Always listening for the wake phrase. The microphone is open while this is on, so it is shown. */
  alwaysOn?: boolean;
  wakePhrase?: string | null;
  mic?: string;
  onToggleAlwaysOn?: () => void;
}

/** Runs a window action. Outside the desktop app (a browser) there is no window to act on. */
function win(action: (w: ReturnType<typeof getCurrentWindow>) => Promise<unknown>) {
  try {
    action(getCurrentWindow()).catch(() => {});
  } catch {
    /* not running inside the desktop app */
  }
}

/**
 * The window's own title bar. Drag it to move the window, double-click to
 * maximise. The window has no native frame, so this carries the buttons too.
 */
export function TitleBar({ title, sidebarOpen, studioOpen, onToggleSidebar, onToggleStudio, barOpen, onToggleBar, alwaysOn, wakePhrase, mic, onToggleAlwaysOn }: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let alive = true;
    const check = () => {
      try {
        getCurrentWindow()
          .isMaximized()
          .then((m) => alive && setMaximized(m))
          .catch(() => {});
      } catch {
        /* not running inside the desktop app */
      }
    };
    check();
    window.addEventListener('resize', check);
    return () => {
      alive = false;
      window.removeEventListener('resize', check);
    };
  }, []);

  const tool =
    'h-7 w-7 rounded-md flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-slate-200/80 dark:hover:bg-white/10 hover:text-slate-900 dark:hover:text-slate-100 transition';
  const ctl =
    'h-full w-11 flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-slate-200/80 dark:hover:bg-white/10 transition';

  return (
    <header
      data-tauri-drag-region
      className="relative z-40 h-9 shrink-0 flex items-center select-none bg-slate-100 dark:bg-[#080b0a] border-b border-slate-200 dark:border-white/8"
    >
      <div className="pl-2.5 pr-1 flex items-center gap-2 h-full">
        <div
          data-tauri-drag-region
          className="w-5 h-5 rounded-md bg-emerald-500/15 border border-emerald-500/40 text-emerald-600 dark:text-emerald-300 flex items-center justify-center font-mono text-[8.5px] font-bold"
        >
          CD
        </div>
        <button
          type="button"
          onClick={onToggleSidebar}
          title={sidebarOpen ? 'Hide sidebar' : 'Show sidebar'}
          aria-label={sidebarOpen ? 'Hide sidebar' : 'Show sidebar'}
          aria-pressed={sidebarOpen}
          className={`${tool} ${sidebarOpen ? 'text-slate-800 dark:text-slate-100' : ''}`}
        >
          <PanelLeft className="w-4 h-4" />
        </button>
      </div>

      <div
        data-tauri-drag-region
        className="flex-1 min-w-0 px-3 text-center text-[12px] font-medium text-slate-500 dark:text-slate-400 truncate pointer-events-none"
      >
        {title}
      </div>

      <div className="pr-1 flex items-center h-full">
        {onToggleAlwaysOn && (
          <button
            type="button"
            onClick={onToggleAlwaysOn}
            aria-pressed={!!alwaysOn}
            aria-label={alwaysOn ? 'Stop listening for the wake phrase' : 'Listen for the wake phrase'}
            title={
              alwaysOn
                ? `Listening for “${wakePhrase ?? 'hey jarvis'}”${mic ? ` on ${mic}` : ''}. Nothing is recorded until you say it. Click to turn off.`
                : `Turn on: always listen for “${wakePhrase ?? 'hey jarvis'}”. Nothing is recorded until you say it.`
            }
            className={`mr-1 h-7 px-2 rounded-md flex items-center gap-1.5 text-[11.5px] transition ${
              alwaysOn
                ? 'text-emerald-600 dark:text-emerald-300 bg-emerald-500/10 hover:bg-emerald-500/20'
                : 'text-slate-500 dark:text-slate-400 hover:bg-slate-200/80 dark:hover:bg-white/10'
            }`}
          >
            {alwaysOn ? <Mic className="w-3.5 h-3.5" /> : <MicOff className="w-3.5 h-3.5" />}
            {alwaysOn ? 'Hey Jarvis' : <span className="hidden md:inline">Hey Jarvis off</span>}
            {alwaysOn && <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />}
          </button>
        )}
        <LockButton />
        <button
          type="button"
          onClick={onToggleBar}
          title={barOpen ? 'Hide the side bar (runner, toolbench)' : 'Show the side bar (runner, toolbench)'}
          aria-label={barOpen ? 'Hide the side bar' : 'Show the side bar'}
          aria-pressed={barOpen}
          className={`${tool} ${barOpen ? 'text-slate-800 dark:text-slate-100' : ''}`}
        >
          <SlidersHorizontal className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={onToggleStudio}
          title={studioOpen ? 'Hide tools panel' : 'Show tools panel'}
          aria-label={studioOpen ? 'Hide tools panel' : 'Show tools panel'}
          aria-pressed={studioOpen}
          className={`${tool} mr-1 ${studioOpen ? 'text-slate-800 dark:text-slate-100' : ''}`}
        >
          <PanelRight className="w-4 h-4" />
        </button>
        <button type="button" onClick={() => win((w) => w.minimize())} title="Minimize" aria-label="Minimize" className={ctl}>
          <Minus className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={() => win((w) => w.toggleMaximize())}
          title={maximized ? 'Restore' : 'Maximize'}
          aria-label={maximized ? 'Restore' : 'Maximize'}
          className={ctl}
        >
          {maximized ? <Copy className="w-3.5 h-3.5" /> : <Square className="w-3.5 h-3.5" />}
        </button>
        <button
          type="button"
          onClick={() => win((w) => w.close())}
          title="Close"
          aria-label="Close"
          className="h-full w-11 flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-red-600 hover:text-white transition"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
