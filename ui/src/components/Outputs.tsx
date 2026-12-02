import { FileText } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { api, type ReportFile } from '../api';
import { Section } from './BarSections';

/** Tell the Outputs list that a report was just made. */
export const REPORTS_CHANGED = 'ctfdeck:reports';

/** The PDF reports of this challenge, like the Outputs of a coding session: click one to open it. */
export function Outputs({ challengeId, onToast }: { challengeId: string; onToast: (m: string) => void }) {
  const [files, setFiles] = useState<ReportFile[]>([]);
  const load = useCallback(() => {
    api.reports(challengeId).then((r) => setFiles(r.reports)).catch(() => setFiles([]));
  }, [challengeId]);
  useEffect(() => {
    load();
    window.addEventListener(REPORTS_CHANGED, load);
    return () => window.removeEventListener(REPORTS_CHANGED, load);
  }, [load]);
  if (files.length === 0) return null;
  return (
    <Section title="Outputs">
      <div className="space-y-1">
        {files.slice(0, 5).map((f) => (
          <button
            key={f.name}
            type="button"
            title={`Open ${f.name} (${Math.max(1, Math.round(f.bytes / 1024))} KB)`}
            onClick={() => api.openReport(challengeId, f.name).catch((e) => onToast(String(e)))}
            className="w-full text-left px-2 py-1.5 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[11.5px] flex items-center gap-2 text-slate-700 dark:text-slate-200"
          >
            <FileText className="w-3.5 h-3.5 shrink-0 text-emerald-600" />
            <span className="truncate">{f.name.replace(/^report-/, 'Report ').replace(/\.pdf$/, '')}</span>
          </button>
        ))}
      </div>
    </Section>
  );
}
