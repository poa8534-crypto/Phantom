import type { StageTask } from './VoiceStage';

export type NodeState = 'running' | 'waiting' | 'done';
export interface MapNode {
  id: string;
  label: string;
  state: NodeState;
}

const COLOUR: Record<NodeState, string> = { running: '#f59e0b', waiting: '#38bdf8', done: '#10b981' };

/** Who is working and on what: Phantom in the middle, each agent and step of the check around it. */
export function nodesOf(tasks: StageTask[], steps: { id: string; command: string; status: string; result: string }[]): MapNode[] {
  const agents: MapNode[] = tasks
    .filter((t) => t.id !== 'check')
    .map((t) => ({ id: `a:${t.id}`, label: t.label, state: t.waiting ? 'waiting' : 'running' }));
  const stepNodes: MapNode[] = steps.slice(-8).map((s) => ({
    id: `s:${s.id}`,
    label: s.command.split(' ')[0],
    state: s.status === 'pending' ? 'waiting' : s.result ? 'done' : 'running',
  }));
  return [...agents, ...stepNodes].slice(0, 12);
}

export function AgentsMap({ nodes }: { nodes: MapNode[] }) {
  if (nodes.length === 0) return null;
  const size = 176;
  const c = size / 2;
  const radius = 62;
  const running = nodes.filter((n) => n.state === 'running').length;
  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between">
        <h2 className="text-[10.5px] font-mono font-semibold uppercase tracking-wider text-slate-500">Agents</h2>
        <span className="text-[11px] text-slate-500">
          {nodes.length} · {running} working
        </span>
      </div>
      <svg viewBox={`0 0 ${size} ${size}`} className="w-full h-auto" role="img" aria-label={`${nodes.length} agents and steps, ${running} working`}>
        <circle cx={c} cy={c} r={radius} fill="none" stroke="currentColor" strokeOpacity="0.08" />
        {nodes.map((n, i) => {
          const a = (i / nodes.length) * Math.PI * 2 - Math.PI / 2;
          const x = c + radius * Math.cos(a);
          const y = c + radius * Math.sin(a);
          return (
            <g key={n.id}>
              <line x1={c} y1={c} x2={x} y2={y} stroke={COLOUR[n.state]} strokeOpacity="0.45" />
              <circle cx={x} cy={y} r="6" fill={COLOUR[n.state]}>
                {n.state === 'running' && <animate attributeName="opacity" values="1;0.35;1" dur="1.2s" repeatCount="indefinite" />}
                <title>{`${n.label}: ${n.state}`}</title>
              </circle>
              <text x={x} y={y + (y > c ? 16 : -10)} textAnchor="middle" fontSize="7.5" fill="currentColor" fillOpacity="0.7">
                {n.label.slice(0, 10)}
              </text>
            </g>
          );
        })}
        <circle cx={c} cy={c} r="12" fill="#059669" />
        <text x={c} y={c + 3} textAnchor="middle" fontSize="8" fill="white" fontWeight="600">
          Phantom
        </text>
      </svg>
      <div className="flex gap-3 text-[10.5px] text-slate-500">
        {(['running', 'waiting', 'done'] as NodeState[]).map((s) => (
          <span key={s} className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-full" style={{ background: COLOUR[s] }} /> {s === 'waiting' ? 'waits for you' : s}
          </span>
        ))}
      </div>
    </div>
  );
}
