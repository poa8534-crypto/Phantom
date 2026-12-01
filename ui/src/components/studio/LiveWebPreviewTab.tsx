import { Loader2, RotateCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Challenge, HttpLogEntry } from '../../types';

interface LiveWebPreviewTabProps {
  challenge: Challenge;
  isFetching: boolean;
  scanPulseKey: number;
  onFetchUrl: (url: string) => void;
}

export function LiveWebPreviewTab({
  challenge,
  isFetching,
  onFetchUrl,
}: LiveWebPreviewTabProps) {
  const { webPreview, httpLogs } = challenge;
  const [urlInput, setUrlInput] = useState(webPreview.url);
  const [selectedLog, setSelectedLog] = useState<HttpLogEntry | null>(null);

  useEffect(() => {
    setUrlInput(webPreview.url);
  }, [webPreview.url]);

  return (
    <div className="flex-1 flex flex-col min-h-0 p-4 pb-14 gap-3 overflow-hidden">
      {/* Embedded Browser Viewport Card */}
      <div className="flex-1 min-h-[230px] rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 flex flex-col overflow-hidden">
        {/* Browser Chrome & Editable URL Bar */}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (urlInput.trim()) onFetchUrl(urlInput.trim());
          }}
          className="h-11 px-3.5 bg-slate-50 dark:bg-emerald-950/40 border-b border-slate-200 dark:border-emerald-500/20 flex items-center justify-between gap-3 shrink-0"
        >
          <div className="flex items-center gap-1.5 shrink-0">
            <span className="w-2.5 h-2.5 rounded-full bg-red-500/80" />
            <span className="w-2.5 h-2.5 rounded-full bg-amber-500/75" />
            <span className="w-2.5 h-2.5 rounded-full bg-emerald-500/80" />
          </div>

          <div className="flex-1 max-w-2xl h-7 px-3 rounded-lg bg-white dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/25 flex items-center justify-between gap-2 font-mono text-[11.5px]">
            <div className="flex items-center gap-2 flex-1 min-w-0">
              <span className="text-emerald-600 dark:text-emerald-400 font-semibold shrink-0">
                HTTP
              </span>
              <input
                type="text"
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                aria-label="Target URL"
                className="w-full bg-transparent text-slate-900 dark:text-emerald-100 focus:outline-none truncate"
              />
            </div>
            <span className="text-[10px] font-mono text-emerald-700 dark:text-emerald-300 font-semibold shrink-0">
              {webPreview.statusText}
            </span>
          </div>

          <button
            type="submit"
            disabled={isFetching}
            className="h-7 px-2.5 rounded-lg bg-emerald-50 dark:bg-emerald-950/80 hover:bg-emerald-100 dark:hover:bg-emerald-900/80 border border-emerald-300 dark:border-emerald-500/45 text-[11px] font-mono font-medium text-emerald-700 dark:text-emerald-300 flex items-center gap-1.5 transition shrink-0 disabled:opacity-50"
          >
            {isFetching ? (
              <Loader2 className="w-3 h-3 animate-spin" />
            ) : (
              <RotateCw className="w-3 h-3" />
            )}
            <span>{isFetching ? 'Fetching' : 'Fetch'}</span>
          </button>
        </form>

        {/* Rendered Target DOM Inspector */}
        <div className="relative flex-1 bg-slate-50/70 dark:bg-[#050907] overflow-y-auto p-5 select-text">
          {isFetching && (
            <div className="ai-scan-line pointer-events-none absolute left-0 right-0 h-[1.5px] bg-gradient-to-r from-transparent via-emerald-500 to-transparent z-20" />
          )}

          <div className="max-w-2xl mx-auto space-y-4">
            {/* Target Identity Row */}
            <div className="flex items-center justify-between pb-3 border-b border-slate-200 dark:border-emerald-500/20">
              <div className="flex items-center gap-2.5 min-w-0">
                <div className="w-7 h-7 rounded-lg bg-emerald-50 dark:bg-emerald-950 border border-emerald-300 dark:border-emerald-500/45 text-emerald-700 dark:text-emerald-300 font-mono text-xs font-bold flex items-center justify-center shrink-0">
                  {challenge.shortCode}
                </div>
                <div className="min-w-0">
                  <div className="text-xs font-bold text-slate-900 dark:text-emerald-50 truncate">
                    {webPreview.title}
                  </div>
                  <div className="text-[10.5px] font-mono text-slate-500 dark:text-emerald-400/70 truncate">
                    Last scanned {webPreview.lastScannedAt} · {webPreview.endpoints.length} endpoints
                  </div>
                </div>
              </div>
              <span className="text-[10.5px] font-mono text-amber-700 dark:text-red-300 shrink-0">
                {webPreview.poweredBy}
              </span>
            </div>

            {/* DOM #1: Exposed Endpoints & Forms */}
            <div className="p-3.5 rounded-xl bg-white dark:bg-emerald-950/35 border border-emerald-400 dark:border-emerald-500/60 shadow-toxic-glow space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-mono font-semibold text-emerald-700 dark:text-emerald-300 uppercase">
                  Links and forms
                </span>
                <span className="text-[10px] font-mono text-slate-500 dark:text-emerald-300/75">
                  {webPreview.forms.length} form(s)
                </span>
              </div>
              <div className="flex items-center gap-2">
                <code className="flex-1 px-2.5 py-1.5 rounded-lg bg-slate-900 dark:bg-[#030504] border border-slate-700 dark:border-emerald-500/25 font-mono text-xs text-emerald-300 truncate">
                  {webPreview.rawSnippet}
                </code>
                <span className="px-2.5 py-1.5 rounded-lg bg-emerald-600 dark:bg-emerald-500 text-white dark:text-slate-950 font-mono font-bold text-[11px] shrink-0">
                  {webPreview.statusCode || 'IDLE'}
                </span>
              </div>
              {webPreview.endpoints.length > 0 && (
                <div className="flex flex-wrap gap-2 pt-1 font-mono text-[11px] text-slate-600 dark:text-emerald-200/80">
                  {webPreview.endpoints.slice(0, 40).map((ep) => (
                    <span key={ep} className="underline decoration-emerald-500/40">
                      {ep}
                    </span>
                  ))}
                </div>
              )}
            </div>

            {(webPreview.headers || webPreview.forms.length > 0) && (
              <div className="p-3.5 rounded-xl bg-white dark:bg-black/60 border border-slate-200 dark:border-emerald-500/20 space-y-2">
                <span className="text-[11px] font-mono font-semibold text-slate-700 dark:text-emerald-300/80">
                  Response headers and forms
                </span>
                <pre className="font-mono text-[11px] text-emerald-300 bg-slate-900 dark:bg-[#030504] p-2.5 rounded-lg overflow-x-auto">
                  {webPreview.headers}
                  {webPreview.forms.map(
                    (f) => `\n\n${f.method} ${f.action || '(same page)'}  fields: ${f.inputs.join(', ') || 'none'}`,
                  )}
                </pre>
              </div>
            )}

            {/* DOM #2: HTML Source Comments */}
            <div className="p-3.5 rounded-xl bg-white dark:bg-black/60 border border-slate-200 dark:border-emerald-500/20 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-mono font-semibold text-slate-700 dark:text-emerald-300/80">
                  HTML comments
                </span>
                <span className="text-[10px] font-mono font-semibold text-emerald-700 dark:text-emerald-300">
                  {webPreview.htmlComments.length} found
                </span>
              </div>
              {webPreview.htmlComments.length > 0 ? (
                <pre className="font-mono text-[11px] text-emerald-300 bg-slate-900 dark:bg-[#030504] p-2.5 rounded-lg border border-slate-700 dark:border-emerald-500/20 overflow-x-auto select-text">
                  {webPreview.htmlComments.join('\n')}
                </pre>
              ) : (
                <p className="text-[11.5px] text-slate-500 dark:text-emerald-300/60">
                  No HTML source comments discovered on this route.
                </p>
              )}
            </div>

          </div>
        </div>
      </div>

      {/* Bottom Split Drawer: Live HTTP Traffic Stream */}
      <div className="h-44 shrink-0 rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 flex flex-col overflow-hidden">
        <div className="h-8 px-3.5 bg-slate-50 dark:bg-emerald-950/40 border-b border-slate-200 dark:border-emerald-500/20 flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2">
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 pulse-dot" />
            <span className="text-[11px] font-semibold text-slate-900 dark:text-emerald-50">
              Requests Made
            </span>
          </div>
          <span className="font-mono text-[10.5px] text-slate-500 dark:text-emerald-400/75 tabular-nums">
            {httpLogs.length} request(s)
          </span>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-slate-200 dark:divide-emerald-500/15 font-mono text-[11px] tabular-nums">
          {httpLogs.length === 0 ? (
            <div className="p-4 text-center text-slate-400 dark:text-emerald-400/60">
              No requests yet. Type an address above and press Fetch.
            </div>
          ) : (
            httpLogs.map((req) => (
              <div key={req.id}>
                <button
                  type="button"
                  onClick={() =>
                    setSelectedLog((cur) => (cur?.id === req.id ? null : req))
                  }
                  className="w-full text-left px-3.5 py-2 hover:bg-slate-50 dark:hover:bg-emerald-950/40 flex items-center justify-between gap-2 transition"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="text-emerald-700 dark:text-emerald-300 font-semibold shrink-0">
                      {req.method}
                    </span>
                    <span className="text-slate-800 dark:text-emerald-100 truncate">
                      {req.url}
                    </span>
                  </div>
                  <div className="flex items-center gap-2.5 shrink-0">
                    <span className="text-slate-500 dark:text-emerald-400/70 hidden sm:inline truncate max-w-[180px]">
                      {req.note}
                    </span>
                    <span
                      className={`px-1.5 py-0.5 rounded font-semibold ${
                        req.status >= 400
                          ? 'bg-red-100 dark:bg-red-950 text-red-700 dark:text-red-300'
                          : 'bg-emerald-100 dark:bg-emerald-950 text-emerald-700 dark:text-emerald-300'
                      }`}
                    >
                      {req.status}
                    </span>
                    <span className="text-slate-400 dark:text-emerald-400/60 w-10 text-right">
                      {req.latencyMs}ms
                    </span>
                  </div>
                </button>
                {selectedLog?.id === req.id && req.bodySnippet && (
                  <div className="px-4 py-2 bg-slate-900 dark:bg-[#030504] text-emerald-200 text-[10.5px] border-t border-slate-200 dark:border-emerald-500/20 overflow-x-auto">
                    {req.bodySnippet}
                  </div>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
