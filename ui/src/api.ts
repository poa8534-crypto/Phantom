// Everything the interface asks of the Rust backend.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import type { AgentModelId, Challenge, TargetAnswer, WorkspaceState } from './types';
import { isLockedError, lockChanged } from './auth/lockState';
import type { HostFirewall } from './security/hostfw';

const TIME_KEYS = new Set(['timestamp', 'createdAt', 'uploadedAt', 'discoveredAt', 'lastScannedAt']);

// The backend sends times as milliseconds in a string.
function readable<T>(value: T): T {
  if (Array.isArray(value)) return value.map(readable) as T;
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value).map(([key, v]) => [
        key,
        TIME_KEYS.has(key) && typeof v === 'string' && /^\d+$/.test(v)
          ? new Date(Number(v)).toTimeString().slice(0, 5)
          : readable(v),
      ]),
    ) as T;
  }
  return value;
}

// Actions run on this computer, or on the paired host chosen in the menu.
// A refusal because of the app lock brings the lock screen up at once.
const call = async <T>(command: string, args: Record<string, unknown> = {}) =>
  readable(
    await invoke<T>('call', { command, args }).catch((e: unknown) => {
      if (isLockedError(e)) lockChanged();
      throw e;
    }),
  );

export interface Routing {
  routes: Record<string, string>;
  offline: boolean;
}

export interface HttpRequest {
  method: string;
  url: string;
  headers: string;
  body: string;
  follow: boolean;
  insecure: boolean;
}

export interface RemoteState {
  terminal: boolean;
  current: string | null;
  hosts: { name: string; address: string }[];
  sharing: boolean;
  wanted: boolean;
  address: string | null;
  code: string;
}

export interface WindowInfo {
  id: number;
  title: string;
  application: string;
}

/** What of this desktop waits to go with the next question. */
export interface Attached {
  app: string;
  text: string;
  picture: string | null;
}

export interface Doctor {
  models: { name: string; ready: boolean; loaded: boolean }[];
  kits: { category: string; ready: number; total: number; missing: string[] }[];
  /** "active" when a firewall service runs; "unknown" otherwise (rules cannot be read without root). */
  hostFirewall?: HostFirewall;
}

export interface ScanOptions {
  quick: { command: string; why: string }[];
  standard: { command: string; why: string }[];
  deep: { command: string; why: string }[];
  /** True when the address is a challenge page to read: no scan is offered. */
  page?: boolean;
}

export interface ReportFile {
  name: string;
  bytes: number;
  at: number;
}

export const api = {
  reportPdf: (id: string) => call<{ name: string; reports: ReportFile[] }>('report_pdf', { id }),
  reportAi: (id: string, model: string) => call<{ name: string; fallback: boolean; problems?: string[]; score?: { score: number }; reports: ReportFile[] }>('report_ai', { id, model }),
  rateReport: (id: string, name: string, good: boolean) => call<null>('rate_report', { id, name, good }),
  reports: (id: string) => call<{ reports: ReportFile[] }>('reports', { id }),
  openReport: (id: string, name: string) => call<null>('open_report', { id, name }),
  setSeverity: (id: string, finding: number, severity: string) => call<Challenge>('set_severity', { id, finding, severity }),
  scanOptions: (id: string) => call<ScanOptions>('scan_options', { id }),
  scanPlan: (id: string, depth: string) => call<Challenge>('scan_plan', { id, depth }),
  workspace: () => call<WorkspaceState>('workspace'),
  create: (name: string, category: string, target: string, statement: string) =>
    call<{ state: WorkspaceState; id: string }>('create_challenge', { name, category, target, statement }),
  greet: (part: string, last: string, first: boolean) => call<{ text: string }>('greet', { part, last, first }),
  archive: (id: string, archived = true) => call<WorkspaceState>('archive_challenge', { id, archived }),
  archived: () => call<{ id: string; name: string; category: string }[]>('archived_challenges'),
  remove: (id: string) => call<WorkspaceState>('delete_challenge', { id }),
  update: (id: string, patch: Record<string, string>) => call<Challenge>('update_challenge', { id, patch }),
  ask: (id: string, model: AgentModelId, prompt: string, image?: string, web = false, spoken = false, desktop = false) =>
    call<Challenge>('ask', { id, model, prompt, image: image ?? null, web, spoken, desktop }),
  desktopApps: () => call<string[]>('desktop_apps'),
  desktopLook: (app: string) => call<Attached>('desktop_look', { app }),
  /** An empty app: the whole screen. */
  desktopShot: (app: string) => call<Attached>('desktop_shot', { app }),
  desktopDrop: () => call<null>('desktop_drop'),
  desktopState: () => call<Attached | null>('desktop_state'),
  decide: (id: string, approval: string, approve: boolean, confirm = '', isolated?: boolean) =>
    call<Challenge>('decide', { id, approval, approve, confirm, isolated: isolated ?? null }),
  /** Your click on the target card. */
  verifyTarget: (id: string, answer: TargetAnswer) => call<Challenge>('verify_target', { id, ...answer }),
  stop: () => call<void>('stop'),
  /** Cancel only the reply being written; a running tool or agent is not touched. */
  cancelReply: () => call<void>('cancel_reply'),
  investigate: (id: string, role?: string, focus: number[] = []) =>
    call<{ challenge: Challenge; refused: string[] }>('investigate', { id, role: role ?? null, focus }),
  autonomous: (id: string) =>
    call<{ challenge: Challenge; reason: string; ran: number }>('autonomous', { id }),
  approveBatch: (id: string) => call<Challenge>('approve_batch', { id }),
  approveReadOnly: (id: string) => call<Challenge>('approve_read_only', { id }),
  decideStep: (id: string, approval: string, approve: boolean, isolated: boolean, confirm = '') =>
    call<Challenge>('decide', { id, approval, approve, isolated, confirm }),
  record: (command: string, args: Record<string, unknown>) => call<Challenge>(command, args),
  routing: () => call<Routing>('routing'),
  setRoute: (role: string, model: string) => call<Routing>('set_route', { role, model }),
  setOffline: (offline: boolean) => call<Routing>('set_offline', { offline }),
  writeup: (id: string, model: boolean) =>
    call<{ markdown: string; file: string }>('writeup', { id, model }),
  backup: () => call<string>('backup'),
  webSend: (id: string, request: HttpRequest) =>
    call<{ challenge: Challenge; page: { statusText: string; headers: string; rawSnippet: string } }>(
      'web_send', { id, ...request }),
  webImport: (raw: string, https: boolean) =>
    invoke<{ method: string; url: string; headers: string; body: string }>('call', {
      command: 'web_import', args: { raw, https } }),
  webCurl: (request: HttpRequest) =>
    invoke<string>('call', { command: 'web_curl', args: { ...request } }),
  // Terminal traffic is passed through untouched.
  term: <T>(command: string, args: Record<string, unknown>) => invoke<T>('call', { command, args }),
  onAgent: (handler: (e: { id: string; role: string; model: string; state: string; note: string }) => void) =>
    listen<{ id: string; role: string; model: string; state: string; note: string }>('agent', (e) => handler(e.payload)),
  run: (id: string, line: string) => call<Challenge>('run', { id, line }),
  fetchUrl: (id: string, url: string) => call<Challenge>('fetch_url', { id, url }),
  addFile: (id: string, path: string) => call<Challenge>('add_file', { id, path }),
  triage: (id: string) => call<Challenge>('triage', { id }),
  addFlag: (id: string, value: string, source: string) => call<Challenge>('add_flag', { id, value, source }),
  decode: (id: string, payload: string, method: string) =>
    call<{ challenge: Challenge; decoded: { methodUsed: string; decoded: string } }>('decode', { id, payload, method }),
  // Always the machine you are sitting at.
  windows: () => invoke<WindowInfo[]>('windows'),
  capture: (window: number) => invoke<string>('capture', { window }),
  doctor: () => call<Doctor>('doctor'),
  unloadModel: () => call<void>('unload_model'),
  openBench: (program?: string, args?: string) =>
    invoke<void>('open_bench', { program: program ?? null, args: args ?? null }),

  remoteState: () => invoke<RemoteState>('remote_state'),
  peers: () => invoke<{ name: string; address: string }[]>('peers'),
  setSharing: (on: boolean) => invoke<RemoteState>('set_sharing', { on }),
  setRemoteTerminal: (on: boolean) => invoke<RemoteState>('set_remote_terminal', { on }),
  addHost: (name: string, address: string, code: string) =>
    invoke<RemoteState>('add_host', { name, address, code }),
  useHost: (address: string | null) => invoke<RemoteState>('use_host', { address }),
  forgetHost: (address: string) => invoke<RemoteState>('forget_host', { address }),

  pickFile: async () => {
    const path = await open({ multiple: false, directory: false });
    return typeof path === 'string' ? path : null;
  },
  /** Pieces of the model's reply while it is being written. */
  onReply: (handler: (id: string, text: string) => void) =>
    listen<{ id: string; text: string }>('reply', (e) => handler(e.payload.id, e.payload.text)),
  /** The model asked to show a page, and the backend allowed it. */
  onOpenUrl: (handler: (id: string, url: string) => void) =>
    listen<{ id: string; url: string }>('open_url', (e) => handler(e.payload.id, e.payload.url)),
  /** A challenge was solved: its report, with screenshots, was made. */
  onSolvedReport: (handler: (id: string, name: string, flags: string[]) => void) =>
    listen<{ id: string; name: string; flags: string[] }>('solved_report', (e) => handler(e.payload.id, e.payload.name, e.payload.flags)),
  /** Output of a tool while it runs. */
  onOutput: (handler: (id: string, text: string) => void) =>
    listen<{ id: string; text: string }>('output', (e) => handler(e.payload.id, e.payload.text)),
  /** A challenge changed while a tool was running. */
  onChallenge: (handler: (challenge: Challenge) => void) =>
    listen<Challenge>('challenge', (e) => handler(readable(e.payload))),
  onFileDrag: (hover: (over: boolean) => void, drop: (path: string) => void) =>
    getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === 'enter') hover(true);
      if (e.payload.type === 'leave') hover(false);
      if (e.payload.type === 'drop') {
        hover(false);
        if (e.payload.paths[0]) drop(e.payload.paths[0]);
      }
    }),
};
