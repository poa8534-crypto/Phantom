import { Camera, MousePointerClick, Server, Wrench } from 'lucide-react';
import type { ReactNode } from 'react';
import type { RemoteState } from '../api';
import type { AgentModelId } from '../types';
import { Section } from './BarSections';
import { ConnectionMenu } from './ConnectionMenu';
import { ModelPicker } from './ModelPicker';

export const UTIL_WIDTH = 216;

interface Props {
  modelId: AgentModelId;
  connected: boolean;
  onSelectModel: (m: AgentModelId) => void;
  onConnectionChange: (state: RemoteState) => void;
  onCapture: () => void;
  onControl: () => void;
  onBench: () => void;
  onBackend: () => void;
  /** What is happening, and this challenge's facts. */
  children?: ReactNode;
  /** Pinned to the bottom of the bar. */
  footer?: ReactNode;
}

/** The right-most bar: where the work runs, who answers, and the tools around it. */
export function UtilBar({ modelId, connected, onSelectModel, onConnectionChange, onCapture, onControl, onBench, onBackend, children, footer }: Props) {
  const button =
    'w-full h-8 px-2.5 rounded-lg border border-slate-300 dark:border-white/12 hover:border-emerald-500/60 hover:bg-emerald-500/8 text-[12px] text-slate-700 dark:text-slate-200 flex items-center gap-2 transition';
  return (
    <aside
      aria-label="Environment and tools"
      style={{ width: UTIL_WIDTH }}
      className="shrink-0 h-full min-h-0 flex flex-col gap-5 px-3 py-4 overflow-visible select-none bg-slate-100 dark:bg-[#080b0a] border-l border-slate-200 dark:border-white/8"
    >
      <Section title="Runs on">
        <div className="flex justify-start">
          <ConnectionMenu onChanged={onConnectionChange} />
        </div>
      </Section>
      <Section title="Runner">
        <ModelPicker wide modelId={modelId} onSelectModel={onSelectModel} />
      </Section>
      <Section title="Toolbench">
        <button type="button" onClick={onCapture} className={button}>
          <Camera className="w-3.5 h-3.5" /> Capture
        </button>
        <button type="button" onClick={onControl} className={button}>
          <MousePointerClick className="w-3.5 h-3.5" /> Control
        </button>
        <button type="button" onClick={onBench} className={button}>
          <Wrench className="w-3.5 h-3.5" /> Bench
        </button>
        <button type="button" onClick={onBackend} className={button}>
          <Server className="w-3.5 h-3.5" /> Backend
          <span title={connected ? 'Connected' : 'Offline'} className={`ml-auto w-2 h-2 rounded-full ${connected ? 'bg-emerald-500' : 'bg-red-500'}`} />
        </button>
      </Section>
      {/* Scrolls on its own: the menus above must be able to open past the bar's edge. */}
      <div className="flex-1 min-h-0 overflow-y-auto -mx-3 px-3 pt-5 space-y-5 border-t border-slate-200 dark:border-white/8">{children}</div>
      {footer && <div className="shrink-0 pt-3 border-t border-slate-200 dark:border-white/8">{footer}</div>}
    </aside>
  );
}
