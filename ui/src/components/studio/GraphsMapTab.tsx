import { FileCode2 } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { Challenge, GraphNode, ThemeMode } from '../../types';

interface GraphsMapTabProps {
  challenge: Challenge;
  theme: ThemeMode;
}

export function GraphsMapTab({ challenge, theme }: GraphsMapTabProps) {
  const nodes = challenge.graphNodes;
  const [selectedNodeId, setSelectedNodeId] = useState<string>(
    nodes[1]?.id || nodes[0]?.id || ''
  );
  const [selectedArtifactId, setSelectedArtifactId] = useState<string>(
    challenge.artifacts[0]?.id || ''
  );
  const [scrubIdx, setScrubIdx] = useState<number | null>(null);

  const selectedNode: GraphNode | undefined =
    nodes.find((n) => n.id === selectedNodeId) || nodes[0];

  const activeArtifact =
    challenge.artifacts.find((a) => a.id === selectedArtifactId) ||
    challenge.artifacts[0];

  const isLight = theme === 'light';

  // Position up to 4 nodes in a crisp left-to-right attack graph layout
  const layoutPositions = useMemo(() => {
    const map = new Map<string, { x: number; y: number; w: number; h: number }>();
    nodes.slice(0, 6).forEach((node, idx) => {
      if (idx === 0) map.set(node.id, { x: 12, y: 50, w: 162, h: 64 });
      else if (idx === 1) map.set(node.id, { x: 234, y: 46, w: 170, h: 72 });
      else if (idx === 2) map.set(node.id, { x: 464, y: 10, w: 166, h: 56 });
      else if (idx === 3) map.set(node.id, { x: 464, y: 98, w: 166, h: 56 });
      else map.set(node.id, { x: 234 + (idx - 4) * 180, y: 124, w: 162, h: 46 });
    });
    return map;
  }, [nodes]);

  // Compute SVG polyline & area path from real artifact entropy points
  const entropySvg = useMemo(() => {
    const pts = activeArtifact?.entropyPoints ?? [];
    if (pts.length === 0) {
      return { linePath: '', areaPath: '', coords: [] as Array<{ x: number; y: number; hexOffset: string; entropy: number }> };
    }
    const minX = 40;
    const maxX = 608;
    const minY = 16;
    const maxY = 130;
    const coords = pts.map((p, idx) => {
      const ratio = pts.length === 1 ? 0.5 : idx / (pts.length - 1);
      const x = Number((minX + ratio * (maxX - minX)).toFixed(1));
      const y = Number((maxY - p.entropy * (maxY - minY)).toFixed(1));
      return { x, y, hexOffset: p.hexOffset, entropy: p.entropy };
    });

    const linePath = coords
      .map((c, idx) => `${idx === 0 ? 'M' : 'L'} ${c.x} ${c.y}`)
      .join(' ');
    const areaPath = `${linePath} L ${coords[coords.length - 1].x} ${maxY} L ${coords[0].x} ${maxY} Z`;

    return { linePath, areaPath, coords };
  }, [activeArtifact]);

  const activePoint = useMemo(() => {
    if (!entropySvg.coords.length) return null;
    if (scrubIdx !== null && entropySvg.coords[scrubIdx]) {
      return entropySvg.coords[scrubIdx];
    }
    // Default to peak entropy coordinate
    let best = entropySvg.coords[0];
    for (const c of entropySvg.coords) {
      if (c.entropy >= best.entropy) best = c;
    }
    return best;
  }, [entropySvg.coords, scrubIdx]);

  return (
    <div className="flex-1 overflow-y-auto p-4 pb-16 space-y-4">
      {/* Attack-Surface Dependency Graph */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
              Attack-Surface &amp; Carving Dependency Graph
            </h2>
            <p className="text-[11.5px] text-slate-500 dark:text-emerald-300/70 mt-0.5">
              Click any node to inspect discovered endpoints, artifact offsets, and captured flags
            </p>
          </div>
          {selectedNode && (
            <span className="text-[11px] font-mono px-2.5 py-1 rounded-lg bg-emerald-50 dark:bg-emerald-950 border border-emerald-300 dark:border-emerald-500/40 text-emerald-700 dark:text-emerald-300">
              Selected: {selectedNode.label}
            </span>
          )}
        </div>

        <div className="w-full overflow-x-auto">
          <svg viewBox="0 0 640 168" className="w-full min-w-[520px] h-40 select-none">
            <defs>
              <marker id="arrowEmerald" markerWidth="7" markerHeight="7" refX="6" refY="3.5" orient="auto">
                <path d="M0,0 L7,3.5 L0,7 Z" fill="#10B981" />
              </marker>
              <marker id="arrowCrimson" markerWidth="7" markerHeight="7" refX="6" refY="3.5" orient="auto">
                <path d="M0,0 L7,3.5 L0,7 Z" fill="#EF4444" />
              </marker>
            </defs>

            {challenge.graphEdges.map((edge, idx) => {
              const fromPos = layoutPositions.get(edge.from);
              const toPos = layoutPositions.get(edge.to);
              if (!fromPos || !toPos) return null;
              const x1 = fromPos.x + fromPos.w;
              const y1 = fromPos.y + fromPos.h / 2;
              const x2 = toPos.x;
              const y2 = toPos.y + toPos.h / 2;
              const midX = (x1 + x2) / 2;
              const isExploit = edge.kind === 'exploit';
              return (
                <path
                  key={`${edge.from}-${edge.to}-${idx}`}
                  d={`M ${x1} ${y1} C ${midX} ${y1}, ${midX} ${y2}, ${x2} ${y2}`}
                  fill="none"
                  stroke={isExploit ? '#EF4444' : '#10B981'}
                  strokeWidth={1.6}
                  strokeDasharray={isExploit ? '3 3' : undefined}
                  markerEnd={isExploit ? 'url(#arrowCrimson)' : 'url(#arrowEmerald)'}
                />
              );
            })}

            {nodes.slice(0, 6).map((node) => {
              const pos = layoutPositions.get(node.id);
              if (!pos) return null;
              const selected = selectedNode?.id === node.id;
              const fill = isLight
                ? selected
                  ? '#ECFDF5'
                  : '#FFFFFF'
                : selected
                ? '#0A2218'
                : '#060E0A';
              const stroke = isLight
                ? selected
                  ? '#059669'
                  : '#CBD5E1'
                : selected
                ? '#10B981'
                : '#1E3A2F';
              return (
                <g
                  key={node.id}
                  className="node-card"
                  onClick={() => setSelectedNodeId(node.id)}
                >
                  <rect
                    className="node-box"
                    x={pos.x}
                    y={pos.y}
                    width={pos.w}
                    height={pos.h}
                    rx={12}
                    fill={fill}
                    stroke={stroke}
                    strokeWidth={selected ? 1.75 : 1.25}
                  />
                  <text
                    x={pos.x + 12}
                    y={pos.y + 22}
                    className={`font-mono text-[11px] font-semibold ${
                      isLight ? 'fill-slate-900' : 'fill-emerald-100'
                    }`}
                  >
                    {node.label.slice(0, 20)}
                  </text>
                  <text
                    x={pos.x + 12}
                    y={pos.y + 40}
                    className={`font-mono text-[10px] ${
                      node.kind === 'flag'
                        ? isLight
                          ? 'fill-amber-700'
                          : 'fill-red-400'
                        : isLight
                        ? 'fill-emerald-700'
                        : 'fill-emerald-300'
                    }`}
                  >
                    {node.sublabel.slice(0, 22)}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>

        {selectedNode && (
          <div className="px-3.5 py-2.5 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-200 dark:border-emerald-500/20 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="font-mono text-[11.5px] text-emerald-700 dark:text-emerald-300 font-semibold">
              {selectedNode.label} · {selectedNode.sublabel}
            </div>
            <div className="text-slate-600 dark:text-emerald-300/75 text-[11.5px]">
              {selectedNode.detail}
            </div>
          </div>
        )}
      </div>

      {/* Real Computed Shannon Entropy Chart */}
      <div className="rounded-2xl bg-white dark:bg-black/75 border border-slate-200 dark:border-emerald-500/25 p-4 space-y-3">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold text-slate-900 dark:text-emerald-50">
              Binary Shannon Entropy &amp; Anomaly Spike
            </h2>
            <p className="text-[11.5px] text-slate-500 dark:text-emerald-300/70 mt-0.5">
              Computed from actual artifact bytes (0.0–1.0). Scrub along the curve to inspect byte offsets.
            </p>
          </div>

          <div className="flex items-center gap-2">
            {challenge.artifacts.length > 0 && (
              <select
                value={activeArtifact?.id || ''}
                onChange={(e) => {
                  setSelectedArtifactId(e.target.value);
                  setScrubIdx(null);
                }}
                aria-label="Select artifact"
                className="h-7 px-2 rounded-lg bg-slate-50 dark:bg-[#030504] border border-slate-300 dark:border-emerald-500/30 font-mono text-[11px] text-slate-800 dark:text-emerald-200 focus:outline-none"
              >
                {challenge.artifacts.map((art) => (
                  <option key={art.id} value={art.id}>
                    {art.name} ({art.sizeBytes}B)
                  </option>
                ))}
              </select>
            )}

            {activePoint && (
              <div className="px-2.5 py-1 rounded-lg bg-emerald-50 dark:bg-emerald-950 border border-emerald-300 dark:border-emerald-500/40 font-mono text-[11px] tabular-nums">
                <span className="font-semibold text-slate-900 dark:text-emerald-50">
                  {activePoint.hexOffset}
                </span>
                <span className="text-slate-400 dark:text-emerald-500/60 mx-1">·</span>
                <span className="text-emerald-700 dark:text-emerald-300 font-semibold">
                  {activePoint.entropy.toFixed(3)} entropy
                </span>
              </div>
            )}
          </div>
        </div>

        {activeArtifact ? (
          <>
            <div className="w-full h-44 select-none">
              <svg
                viewBox="0 0 620 162"
                className="w-full h-full overflow-visible"
                onMouseMove={(e) => {
                  if (!entropySvg.coords.length) return;
                  const rect = e.currentTarget.getBoundingClientRect();
                  const svgX = ((e.clientX - rect.left) / rect.width) * 620;
                  const pct = Math.max(0, Math.min(1, (svgX - 40) / (608 - 40)));
                  const idx = Math.round(pct * (entropySvg.coords.length - 1));
                  setScrubIdx(idx);
                }}
                onMouseLeave={() => setScrubIdx(null)}
              >
                <defs>
                  <linearGradient id="shadowAreaGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#10B981" stopOpacity="0.32" />
                    <stop offset="100%" stopColor="#10B981" stopOpacity="0.02" />
                  </linearGradient>
                </defs>

                <line x1="40" y1="16" x2="608" y2="16" stroke="rgba(16,185,129,0.18)" strokeDasharray="3 3" />
                <line x1="40" y1="54" x2="608" y2="54" stroke="rgba(16,185,129,0.18)" strokeDasharray="3 3" />
                <line x1="40" y1="92" x2="608" y2="92" stroke="rgba(16,185,129,0.18)" strokeDasharray="3 3" />
                <line x1="40" y1="130" x2="608" y2="130" stroke="rgba(16,185,129,0.35)" />

                <text x="32" y="19" textAnchor="end" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  1.0
                </text>
                <text x="32" y="57" textAnchor="end" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  0.67
                </text>
                <text x="32" y="95" textAnchor="end" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  0.33
                </text>
                <text x="32" y="133" textAnchor="end" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  0.0
                </text>

                {entropySvg.areaPath && (
                  <path d={entropySvg.areaPath} fill="url(#shadowAreaGrad)" />
                )}
                {entropySvg.linePath && (
                  <path
                    d={entropySvg.linePath}
                    fill="none"
                    stroke="#10B981"
                    strokeWidth="2.2"
                    strokeLinecap="round"
                  />
                )}

                {activePoint && (
                  <>
                    <line
                      x1={activePoint.x}
                      y1="16"
                      x2={activePoint.x}
                      y2="130"
                      stroke="#EF4444"
                      strokeWidth="1.2"
                      strokeDasharray="2 2"
                    />
                    <circle
                      cx={activePoint.x}
                      cy={activePoint.y}
                      r="4.5"
                      fill="#EF4444"
                      stroke={isLight ? '#FFFFFF' : '#030504'}
                      strokeWidth="2"
                    />
                  </>
                )}

                <text x="40" y="150" textAnchor="start" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  0x00000
                </text>
                <text x="324" y="150" textAnchor="middle" className="fill-amber-700 dark:fill-red-400 font-mono text-[10px] font-medium">
                  Peak {activeArtifact.peakEntropyValue} @ {activeArtifact.peakEntropyOffset}
                </text>
                <text x="608" y="150" textAnchor="end" className="fill-slate-400 dark:fill-emerald-400/70 font-mono text-[10px]">
                  0x{activeArtifact.sizeBytes.toString(16).padStart(5, '0')}
                </text>
              </svg>
            </div>

            {/* Magic Signature, Strings & Hex Preview */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
              <div className="p-3 rounded-xl bg-slate-50 dark:bg-[#030504] border border-slate-200 dark:border-emerald-500/20 space-y-1.5">
                <div className="flex items-center gap-1.5 text-[11px] font-mono font-semibold text-emerald-700 dark:text-emerald-300">
                  <FileCode2 className="w-3.5 h-3.5" />
                  <span>Magic &amp; Extracted Strings ({activeArtifact.stringsPreview.length})</span>
                </div>
                <div className="text-[11px] font-mono text-slate-600 dark:text-emerald-200/80">
                  {activeArtifact.magicSignature}
                </div>
                <div className="max-h-28 overflow-y-auto font-mono text-[10.5px] text-slate-700 dark:text-emerald-300/85 space-y-0.5 pt-1">
                  {activeArtifact.stringsPreview.slice(0, 14).map((s, idx) => (
                    <div key={idx} className="truncate">
                      {s}
                    </div>
                  ))}
                </div>
              </div>

              <div className="p-3 rounded-xl bg-slate-900 dark:bg-[#030504] border border-slate-700 dark:border-emerald-500/20 space-y-1.5">
                <div className="text-[11px] font-mono font-semibold text-emerald-300">
                  Hex Header Preview (0x000000)
                </div>
                <pre className="max-h-32 overflow-auto font-mono text-[10px] leading-relaxed text-emerald-100/90">
                  {activeArtifact.hexPreview}
                </pre>
              </div>
            </div>
          </>
        ) : (
          <div className="p-6 rounded-xl bg-slate-50 dark:bg-[#030504] border border-dashed border-slate-300 dark:border-emerald-500/25 text-center text-xs text-slate-500 dark:text-emerald-300/70">
            Drop or upload any binary, PCAP, or text file to compute live Shannon entropy, magic bytes, and strings.
          </div>
        )}
      </div>
    </div>
  );
}
