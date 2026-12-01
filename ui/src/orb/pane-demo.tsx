// Dev-only harness: renders the chat pane with a stubbed Tauri bridge so the
// orb states can be inspected in a plain browser. Use ?mode=idle|busy|local|speaking|typing|approval|error
import '../index.css';
import { createRoot } from 'react-dom/client';
import { useEffect, useState } from 'react';
import { ChatCommandPane } from '../components/ChatCommandPane';
import type { Challenge } from '../types';

const cbs = new Map<number, (e: unknown) => void>();
let n = 1;
(window as any).__TAURI_INTERNALS__ = {
  transformCallback: (cb: (e: unknown) => void) => { cbs.set(n, cb); return n++; },
  unregisterCallback: () => {},
  invoke: async (cmd: string, args: any) => {
    if (cmd === 'plugin:event|listen') (window as any).__replyHandler = args.handler;
    if (cmd === 'remote_state') return { terminal: false, current: null, hosts: [], sharing: false, wanted: false, address: null, code: '' };
    if (cmd === 'peers') return [];
    return 1;
  },
};
(window as any).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };

const mode = new URLSearchParams(location.search).get('mode') ?? 'idle';
const base = {
  id: 'c1', shortCode: 'WEB1', name: 'Login bypass', category: 'Web', targetUrl: 'http://10.10.10.5',
  flags: [], artifacts: [], messages: [] as any[],
} as unknown as Challenge;
if (mode === 'approval') base.messages.push({ id: 'm1', role: 'agent', text: 'Try this:', timestamp: '10:02',
  approval: { id: 'a1', status: 'pending', commandPreview: 'nmap -sV 10.10.10.5', riskReason: 'Active scan', args: {} } } as any);
if (mode === 'error') base.messages.push({ id: 'm2', role: 'agent', text: 'Model failed', timestamp: '10:03', isError: true } as any);

function Demo() {
  const [prompt] = useState(mode === 'typing' ? 'what does this' : '');
  useEffect(() => {
    if (mode !== 'speaking') return;
    const iv = setInterval(() => {
      const h = (window as any).__replyHandler;
      cbs.get(h)?.({ event: 'reply', id: 0, payload: { id: 'c1', text: 'word ' } });
    }, 90);
    return () => clearInterval(iv);
  }, []);
  void prompt;
  const busy = mode === 'busy' || mode === 'local' || mode === 'speaking';
  return (
    <ChatCommandPane theme="dark" challenges={[base]} activeChallenge={base}
      modelId={(mode === 'local' ? 'qwen' : 'claude') as any} isBusy={busy} resolvingApprovalId={null}
      pendingPrompt="where do I start" onSelectModel={() => {}} onSelectChallenge={() => {}}
      onOpenChallengeModal={() => {}} onSendCommand={async () => true} onStop={() => {}}
      onResolveApproval={() => {}} onPickFile={() => {}} onOpenInBench={() => {}}
      onOpenScreenCapture={() => {}} onReplayWebScan={() => {}} onConnectionChange={() => {}} />
  );
}
createRoot(document.getElementById('root')!).render(<Demo />);
