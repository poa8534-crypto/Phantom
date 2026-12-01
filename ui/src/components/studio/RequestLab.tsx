import { useEffect, useState } from 'react';
import { api, type HttpRequest } from '../../api';
import type { Challenge } from '../../types';
import { button, card, code, faint, field, primary, title } from './ui';

interface Response {
  statusText: string;
  headers: string;
  rawSnippet: string;
}

const blank = (url: string): HttpRequest => ({ method: 'GET', url, headers: '', body: '', follow: false, insecure: false });

/** Write a request, send it, change it and send it again. */
export function RequestLab({ challenge, onUpdate, onToast }: { challenge: Challenge; onUpdate: (c: Challenge) => void; onToast: (m: string) => void }) {
  const [request, setRequest] = useState(blank(challenge.targetUrl));
  const [response, setResponse] = useState<Response | null>(null);
  const [previous, setPrevious] = useState<Response | null>(null);
  const [raw, setRaw] = useState('');
  const [sending, setSending] = useState(false);

  useEffect(() => {
    setRequest(blank(challenge.targetUrl));
    setResponse(null);
    setPrevious(null);
  }, [challenge.id]);

  const set = (patch: Partial<HttpRequest>) => setRequest((r) => ({ ...r, ...patch }));
  const send = async () => {
    setSending(true);
    try {
      const result = await api.webSend(challenge.id, request);
      onUpdate(result.challenge);
      setPrevious(response);
      setResponse(result.page);
    } catch (e) {
      onToast(String(e));
    }
    setSending(false);
  };

  // Lines that appear in only one of the two newest responses.
  const lines = (r: Response | null) => (r ? `${r.statusText}\n${r.headers}\n${r.rawSnippet}`.split('\n') : []);
  const added = previous ? lines(response).filter((l) => !lines(previous).includes(l)) : [];
  const removed = previous ? lines(previous).filter((l) => !lines(response).includes(l)) : [];

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-16 space-y-3 text-xs text-slate-800 dark:text-emerald-100">
      <div className={card}>
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            send();
          }}
        >
          <select aria-label="Method" className={field} value={request.method} onChange={(e) => set({ method: e.target.value })}>
            {['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'].map((m) => <option key={m}>{m}</option>)}
          </select>
          <input aria-label="Address" className={`${field} flex-1 font-mono`} value={request.url} onChange={(e) => set({ url: e.target.value })} placeholder="http://target/path" />
          <button className={primary} disabled={sending || !request.url}>{sending ? 'Sending...' : 'Send'}</button>
        </form>
        <textarea aria-label="Headers" rows={3} className={`${field} w-full h-auto py-2 font-mono`} value={request.headers} onChange={(e) => set({ headers: e.target.value })} placeholder={'One header per line\nCookie: session=...'} />
        <textarea aria-label="Body" rows={3} className={`${field} w-full h-auto py-2 font-mono`} value={request.body} onChange={(e) => set({ body: e.target.value })} placeholder="Body" />
        <div className="flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={request.follow} onChange={(e) => set({ follow: e.target.checked })} />Follow redirects</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={request.insecure} onChange={(e) => set({ insecure: e.target.checked })} />Accept bad certificates</label>
          <button type="button" className={`${button} ml-auto`} onClick={() => api.webCurl(request).then((c) => navigator.clipboard.writeText(c)).then(() => onToast('Copied as curl')).catch((e) => onToast(String(e)))}>
            Copy as curl
          </button>
        </div>
        <details>
          <summary className={faint}>Paste a raw request from Burp</summary>
          <textarea aria-label="Raw request" rows={4} className={`${field} w-full h-auto py-2 font-mono mt-2`} value={raw} onChange={(e) => setRaw(e.target.value)} />
          <div className="flex gap-2 mt-1">
            {[['Load as http', false], ['Load as https', true]].map(([label, https]) => (
              <button key={String(label)} type="button" className={button} onClick={() => api.webImport(raw, https as boolean).then((r) => set({ ...r, insecure: https as boolean })).catch((e) => onToast(String(e)))}>
                {label}
              </button>
            ))}
          </div>
        </details>
      </div>

      {response && (
        <div className={card}>
          <div className={title}>{response.statusText}</div>
          <pre className={`${code} max-h-40 overflow-auto`}>{response.headers}</pre>
          <pre className={`${code} max-h-72 overflow-auto`}>{response.rawSnippet || '(empty body)'}</pre>
          {previous && (
            <details>
              <summary className={faint}>Compared with the one before: {added.length} new, {removed.length} gone</summary>
              <pre className={`${code} max-h-48 overflow-auto mt-2`}>
                {[...added.map((l) => `+ ${l}`), ...removed.map((l) => `- ${l}`)].join('\n') || 'Same lines.'}
              </pre>
            </details>
          )}
        </div>
      )}

      <div className={card}>
        <div className={title}>History</div>
        {challenge.httpLogs.map((log) => (
          <button
            key={log.id}
            type="button"
            title="Load into the editor"
            onClick={() => setRequest({ ...blank(log.url), ...log.request, method: log.method, url: log.url })}
            className="w-full text-left flex gap-2 font-mono text-[11px] hover:underline"
          >
            <span>{log.method}</span>
            <span className="flex-1 truncate">{log.url}</span>
            <span>{log.status}</span>
            <span className={faint}>{log.latencyMs}ms</span>
          </button>
        ))}
      </div>
    </div>
  );
}
