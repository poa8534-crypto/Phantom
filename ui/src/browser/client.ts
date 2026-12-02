// Commands for the browser panel. They run one after another, so a late "show" never undoes a "hide".
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface PageState {
  url: string;
  title: string;
  loading: boolean;
  back: boolean;
  forward: boolean;
}

let queue: Promise<unknown> = Promise.resolve();
function send<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const next = queue.then(() => invoke<T>(command, args));
  queue = next.catch(() => {});
  return next;
}

export const browser = {
  show: (x: number, y: number, width: number, height: number, url: string | null) =>
    send<void>('browser_show', { x, y, width, height, url }),
  hide: () => send<void>('browser_hide'),
  close: () => send<void>('browser_close'),
  go: (url: string) => send<void>('browser_go', { url }),
  nav: (action: 'back' | 'forward' | 'reload' | 'stop') => send<void>('browser_nav', { action }),
  state: () => send<PageState | null>('browser_state'),
  openExternal: (url: string) => send<void>('open_external', { url }),
  onState: (handler: (state: PageState) => void) => listen<PageState>('browser', (e) => handler(e.payload)),
  onNotice: (handler: (message: string) => void) => listen<string>('browser-notice', (e) => handler(e.payload)),
};
