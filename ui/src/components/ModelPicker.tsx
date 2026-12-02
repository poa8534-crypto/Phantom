import { ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { MODELS, type AgentModelId } from '../types';
import { useDismiss } from '../useDismiss';

/** Which model answers. It sits in the right bar, or in the chat header when the bar has no room. */
export function ModelPicker({ modelId, onSelectModel, wide = false }: { modelId: AgentModelId; onSelectModel: (m: AgentModelId) => void; wide?: boolean }) {
  const [open, setOpen] = useState(false);
  const ref = useDismiss<HTMLDivElement>(open, () => setOpen(false));
  const model = MODELS.find((m) => m.id === modelId)!;
  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-expanded={open}
        className={`h-8 px-2.5 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/50 text-[11.5px] font-mono text-slate-700 dark:text-slate-200 flex items-center gap-1.5 transition whitespace-nowrap ${wide ? 'w-full' : ''}`}
      >
        <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
        <span className="truncate">
          {model.name}
          <span className="@max-lg:hidden">{model.local ? ' · local' : ' · cloud'}</span>
        </span>
        <ChevronDown className="w-3 h-3 opacity-70 ml-auto shrink-0" />
      </button>

      {open && (
        <div data-covers className="absolute right-0 mt-2 w-72 rounded-xl border border-slate-200 dark:border-white/12 bg-white dark:bg-[#0f1513] shadow-xl p-2 z-50">
          <div className="px-2.5 py-1.5 border-b border-slate-200 dark:border-white/8 mb-1">
            <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">Model</div>
            <div className="text-[11px] text-slate-500">Models only reply with text. You approve every command.</div>
          </div>
          <div className="space-y-1">
            {MODELS.map((m) => (
              <button
                key={m.id}
                type="button"
                onClick={() => {
                  onSelectModel(m.id);
                  setOpen(false);
                }}
                className={`w-full text-left p-2.5 rounded-lg flex items-start justify-between gap-2 transition ${
                  modelId === m.id ? 'bg-emerald-500/10 border border-emerald-500/40' : 'border border-transparent hover:bg-slate-100 dark:hover:bg-white/5'
                }`}
              >
                <div>
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">{m.name}</div>
                  <div className="text-[11px] text-slate-500">{m.detail}</div>
                </div>
                <span className={`text-[10px] font-mono font-semibold shrink-0 ${m.local ? 'text-emerald-700 dark:text-emerald-300' : 'text-amber-700 dark:text-amber-300'}`}>
                  {m.local ? 'LOCAL' : 'CLOUD'}
                </span>
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
