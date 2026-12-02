// Dev-only harness: renders the whole app with a stubbed Tauri bridge and fake
// data, so layouts can be inspected in a plain browser.
// Use ?mode=empty|chat|approval|running|busy|speaking|error
import '../index.css';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/plus-jakarta-sans/400.css';
import '@fontsource/plus-jakarta-sans/600.css';
import { createRoot } from 'react-dom/client';
import App from '../App';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { OverlayApp } from '../components/OverlayApp';
import type { Challenge } from '../types';

const mode = new URLSearchParams(location.search).get('mode') ?? 'chat';
// ?voice=listening|speaking|task shows the voice stage without a microphone.
const voice = new URLSearchParams(location.search).get('voice');
const demoVoice = voice
  ? voice === 'task'
    ? {
        on: true,
        state: 'thinking' as const,
        caption: 'Extracting the archive from the image',
        tasks: [
          { id: '1', label: 'Running binwalk -e evidence.png', detail: 'extracting ZIP archive at 0x1A2F' },
          { id: '2', label: 'Forensics agent', detail: 'Checking the embedded files', progress: 0.6 },
          { id: '3', label: 'Web agent', detail: 'Waiting for your OK on a request', waiting: true },
        ],
      }
    : voice === 'speaking'
      ? { on: true, state: 'speaking' as const, caption: 'Speaking…', transcript: 'The image carries a ZIP archive after the PNG data. I extracted it and found a text file with the next clue.' }
      : { on: true, state: 'listening' as const, caption: 'Listening…', transcript: 'Where do I start with the image?' }
  : undefined;

const cbs = new Map<number, (e: unknown) => void>();
let n = 1;
const w = window as any;
w.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
  transformCallback: (cb: (e: unknown) => void) => { cbs.set(n, cb); return n++; },
  unregisterCallback: () => {},
  invoke: async (cmd: string, args: any) => {
    if (cmd === 'plugin:event|listen') { (w.__handlers ??= {})[args.event] = args.handler; return 1; }
    if (cmd === 'remote_state') return { terminal: false, current: null, hosts: [], sharing: false, wanted: false, address: null, code: '' };
    if (cmd === 'peers') return [];
    if (cmd === 'call' && args.command === 'workspace') return workspace;
    if (cmd === 'voice_status') return { available: true, reason: null, running: false };
    if (cmd === 'voice_send') { simWorker(args.command); return null; }
    if (cmd === 'call' && args.command === 'ask') {
      if (sim) {
        await sleep(900);
        // The assistant answers: a sentence and a command, which the voice must not read out.
        const answer = agent('s2', 'The file is a PNG, so look for hidden data inside it. Run **binwalk** and tell me what it finds.\n\n```run\nbinwalk -e /home/user/.local/share/ctfdeck/work/1/evidence.png\n```', {
          approval: approval('pending', 'binwalk -e /home/user/.local/share/ctfdeck/work/1/evidence.png'),
        });
        return { ...challenges[0], messages: [...challenges[0].messages, user('s1', 'where do I start with the image'), answer] };
      }
      return new Promise(() => {}); // never answers: stays busy
    }
    return null;
  },
};
w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };

const sim = new URLSearchParams(location.search).get('sim') === 'voice';
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const fire = (event: string, payload: unknown) => {
  const h = (w.__handlers ?? {})[event];
  if (h !== undefined) cbs.get(h)?.({ event, id: 0, payload });
};
const say = (payload: unknown) => fire('voice', payload);

/** A pretend voice worker: hears a sentence, then plays back whatever it is told to speak. */
function simWorker(command: any) {
  w.__voiceLog = [...(w.__voiceLog ?? []), command];
  if (command.cmd === 'start') {
    say({ event: 'ready', stt: 'small.en', voice: 'en_US-lessac-medium', source: 'sim' });
    let t = 0;
    const level = setInterval(() => { t += 33; say({ event: 'level', level: t > 1000 && t < 2300 ? 0.5 + 0.4 * Math.sin(t / 60) : 0.03 }); if (t > 9000) clearInterval(level); }, 33);
    setTimeout(() => say({ event: 'vad', speaking: true }), 1000);
    setTimeout(() => say({ event: 'vad', speaking: false }), 2300);
  }
  if (command.cmd === 'finish') setTimeout(() => say({ event: 'transcript', text: 'where do I start with the image', final: true, ms: 420 }), 450);
  if (command.cmd === 'speak') {
    say({ event: 'speech_start', id: command.id });
    let n = 0;
    const iv = setInterval(() => {
      say({ event: 'speech_level', level: 0.4 + 0.4 * Math.sin(n++ / 2) });
      if (n > 40) { clearInterval(iv); say({ event: 'speech_level', level: 0 }); say({ event: 'speech_end', id: command.id, interrupted: false }); }
    }, 50);
  }
}

function challenge(id: string, name: string, category: string, extra: Partial<Challenge> = {}): Challenge {
  return {
    hypotheses: [], findings: [], experiments: [], questions: [], timeline: [], kind: 'ctf', scope: '',
    verification: { state: 'no-target', hosts: [], drift: '', answer: '', by: '', until: '', platform: '' },
    authorisedBy: '', authorisedUntil: '', mode: 'assisted', flagFormat: 'flag{...}', tags: '', localOnly: false,
    id, shortCode: name.slice(0, 3).toUpperCase(), name, category: category as any, targetUrl: '', statement: '',
    notes: '', messages: [], httpLogs: [], terminalLines: [], squadWorkers: [], graphNodes: [], graphEdges: [],
    artifacts: [], flags: [], executionHistory: [], updatedAt: '04:00',
    webPreview: { url: '', statusCode: 0, statusText: '', title: '', poweredBy: '', htmlComments: [], forms: [], endpoints: [], rawSnippet: '', lastScannedAt: '' },
    ...extra,
  } as Challenge;
}

const agent = (id: string, text: string, extra: any = {}) => ({ id, role: 'agent', text, timestamp: '04:19', modelLabel: 'Claude', ...extra });
const user = (id: string, text: string) => ({ id, role: 'operator', text, timestamp: '04:18' });
const approval = (status: string, cmd: string, summary?: string) => ({
  id: 'a' + cmd.length, toolName: 'shell', commandPreview: cmd, target: '', status,
  riskReason: 'Read the command. It runs on this computer only if you approve it.',
  args: { program: cmd.split(' ')[0], line: cmd.split(' ').slice(1).join(' ') }, resultSummary: summary, createdAt: '04:19',
});

const chat = [
  user('1', 'Where do I start with the image?'),
  agent('2', 'The file is a PNG, so start by checking whether anything is hidden inside it. Run `binwalk` to look for embedded files.\n\n```run\nbinwalk evidence.png\n```', {
    approval: approval('approved', 'binwalk evidence.png', 'Finished with exit code 0. 3 signatures found, including a ZIP archive at offset 0x1A2F.'),
  }),
  user('3', 'It found a zip. What next?'),
  agent('4', 'Extract it and look at what is inside. This writes files, so it needs your approval.', {
    approval: approval(mode === 'running' ? 'pending' : 'pending', 'binwalk -e evidence.png'),
  }),
];

const challenges = [
  challenge('c1', 'Practice', 'forensics', {
    targetUrl: '', messages: mode === 'empty' ? [] : (mode === 'error' ? [...chat.slice(0, 2), agent('9', 'The model did not answer.', { isError: true })] : chat) as any,
    flags: [{ id: 'f1', value: 'flag{demo}', source: 'strings', provenance: '', verified: false, state: 'candidate', discoveredAt: '04:10' }] as any,
  }),
  challenge('c2', 'Login bypass', 'web', { targetUrl: 'http://10.10.10.5' }),
  challenge('c3', 'Baby RSA', 'crypto'),
  challenge('c4', 'Stack smash 101', 'pwn'),
];
const workspace = { activeChallengeId: 'c1', challenges };

const qs = new URLSearchParams(location.search);
if (qs.get('alwayson') === '1') { try { localStorage.setItem('ctfdeck.alwaysOn', '1'); } catch { /* ignore */ } }
else { try { localStorage.removeItem('ctfdeck.alwaysOn'); } catch { /* ignore */ } }
createRoot(document.getElementById('root')!).render(
  <ErrorBoundary label="demo">{qs.get('view') === 'overlay' ? <OverlayApp /> : <App demoVoice={demoVoice} />}</ErrorBoundary>,
);
if (qs.get('view') === 'overlay') {
  // Pretend the main window sent what to show.
  setTimeout(() => fire('overlay-state', { state: qs.get('state') ?? 'listening', caption: qs.get('state') === 'thinking' ? 'Thinking…' : 'Listening…', text: qs.get('state') === 'thinking' ? 'where do I start with the image' : undefined }), 400);
}

// ?tab=Runs opens that tab of the tools panel; ?theme=light switches the theme.
const params = new URLSearchParams(location.search);
setTimeout(() => {
  const buttons = [...document.querySelectorAll('button')];
  const tab = params.get('tab');
  if (tab) buttons.find((b) => b.getAttribute('role') === 'tab' && b.textContent?.startsWith(tab))?.click();
  if (params.get('sim') === 'voice') {
    setTimeout(() => { document.body.setAttribute('data-voicelog', JSON.stringify(w.__voiceLog ?? [])); }, 8500);
    buttons.find((b) => b.getAttribute('aria-label') === 'Talk')?.click();
  }
  if (params.get('view') === 'chat') document.querySelector<HTMLElement>('nav button[aria-current], nav .overflow-y-auto button')?.click();
  if (params.get('theme') === 'light') buttons.find((b) => b.textContent?.trim() === 'Light')?.click();
}, 400);
