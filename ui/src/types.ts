export type ThemeMode = 'dark' | 'light';

export type AgentModelId = 'claude' | 'inkling' | 'qwen';

export const MODELS: { id: AgentModelId; name: string; detail: string; local: boolean }[] = [
  { id: 'claude', name: 'Claude', detail: 'Via Claude Code. Challenge data leaves this computer.', local: false },
  { id: 'qwen', name: 'Qwen 3.8 27B', detail: 'Runs on this computer.', local: true },
  { id: 'inkling', name: 'Inkling 2 Mini', detail: 'Runs on this computer. Refusals removed.', local: true },
];

export const CATEGORIES = [
  'web', 'pwn', 'reverse', 'crypto', 'forensics', 'network', 'osint', 'stego', 'misc',
] as const;

export type StudioTab = 'investigate' | 'browser' | 'requests' | 'terminal' | 'shell' | 'flags';

export type ChallengeCategory = (typeof CATEGORIES)[number];

export type ApprovalStatus = 'pending' | 'approved' | 'rejected';

export interface ApprovalRequest {
  id: string;
  toolName: string;
  commandPreview: string;
  target: string;
  riskReason: string;
  status: ApprovalStatus;
  args: Record<string, unknown>;
  resultSummary?: string;
  createdAt: string;
  resolvedAt?: string;
  /** Only reads: nothing is changed, deleted or sent anywhere if you run it. */
  readOnly?: boolean;
  /** Why the word "confirmed" must be typed before this runs, or null. */
  confirm?: string | null;
  /** The same when run isolated: null means isolation is enough. */
  confirmIsolated?: string | null;
}

export interface ChatMessage {
  id: string;
  role: 'operator' | 'agent' | 'system';
  text: string;
  timestamp: string;
  modelLabel?: string;
  attachments?: string[];
  captureTitle?: string;
  findings?: string[];
  approval?: ApprovalRequest;
  isError?: boolean;
}

export interface HttpLogEntry {
  id: string;
  method: string;
  url: string;
  status: number;
  latencyMs: number;
  note: string;
  headers?: Record<string, string>;
  bodySnippet?: string;
  timestamp: string;
  request?: { headers: string; body: string; follow: boolean; insecure: boolean };
}

export interface TerminalLine {
  id: string;
  timestamp: string;
  workerName: string;
  level: 'info' | 'cmd' | 'success' | 'warn' | 'error';
  text: string;
}

export type SquadRole = 'Web Recon' | 'Binary Analyst' | 'Crypto Solver' | 'Exploit Prober';

export interface SquadWorker {
  id: string;
  role: SquadRole;
  status: 'queued' | 'running' | 'waiting_approval' | 'completed' | 'error';
  task: string;
  progress: number;
  logs: string[];
  startedAt: string;
  finishedAt?: string;
}

export interface GraphNode {
  id: string;
  label: string;
  sublabel: string;
  detail: string;
  kind: 'host' | 'endpoint' | 'file' | 'flag';
}

export interface GraphEdge {
  from: string;
  to: string;
  kind: 'normal' | 'exploit';
}

export interface EntropyPoint {
  offset: number;
  hexOffset: string;
  entropy: number;
}

export interface FileArtifact {
  id: string;
  name: string;
  sizeBytes: number;
  mimeType: string;
  magicSignature: string;
  sha256: string;
  stringsPreview: string[];
  hexPreview: string;
  entropyPoints: EntropyPoint[];
  peakEntropyOffset: string;
  peakEntropyValue: number;
  detectedFlags: string[];
  uploadedAt: string;
  path: string;
}

export interface FlagRecord {
  id: string;
  value: string;
  source: string;
  provenance: string;
  verified: boolean;
  state: 'candidate' | 'verified' | 'submitted' | 'rejected';
  discoveredAt: string;
}

export interface Hypothesis {
  id: number;
  text: string;
  status: 'unverified' | 'supported' | 'rejected';
  reason: string;
  source: string;
}

export interface Finding {
  id: number;
  text: string;
  source: string;
  quote: string;
  /** unrated until the analyst or you rate it. */
  severity: 'unrated' | 'info' | 'low' | 'medium' | 'high' | 'critical';
  severityBy: '' | 'model' | 'you';
}

export interface Experiment {
  id: string;
  command: string;
  purpose: string;
  expect: string;
  script: string;
  warning: string;
  status: ApprovalStatus;
  result: string;
  hypothesis: number | null;
  readOnly: boolean;
  confirm?: string | null;
  confirmIsolated?: string | null;
}

/** Whether you have confirmed that the target may be tested. */
export interface Verification {
  state: 'no-target' | 'needed' | 'declined' | 'expired' | 'verified';
  /** The hosts that were confirmed, or that would be. */
  hosts: string[];
  /** A host that turned up since and waits for your answer. */
  drift: string;
  answer: string;
  by: string;
  until: string;
  platform: string;
}

export interface TargetAnswer {
  answer: 'lab' | 'client' | 'contest' | 'no';
  by?: string;
  until?: string;
  platform?: string;
  isolated?: boolean;
}

export interface WebPreviewState {
  url: string;
  statusCode: number;
  statusText: string;
  title: string;
  poweredBy: string;
  headers?: string;
  htmlComments: string[];
  forms: Array<{ action: string; method: string; inputs: string[] }>;
  endpoints: string[];
  rawSnippet: string;
  secretsTable?: Array<{ id: number; service: string; secretValue: string }>;
  activeCursorTarget?: string;
  lastScannedAt: string;
}

export interface ExecutionHistoryItem {
  id: string;
  label: string;
  timestamp: string;
  detail: string;
}

export interface Challenge {
  verification: Verification;
  hypotheses: Hypothesis[];
  findings: Finding[];
  experiments: Experiment[];
  questions: { id: number; text: string }[];
  timeline: { timestamp: string; actor: string; action: string; detail: string }[];
  kind: 'ctf' | 'engagement';
  scope: string;
  authorisedBy: string;
  authorisedUntil: string;
  mode: 'assisted' | 'guided' | 'autonomous';
  flagFormat: string;
  tags: string;
  localOnly: boolean;
  id: string;
  shortCode: string;
  name: string;
  category: ChallengeCategory;
  targetUrl: string;
  statement: string;
  notes: string;
  messages: ChatMessage[];
  httpLogs: HttpLogEntry[];
  terminalLines: TerminalLine[];
  squadWorkers: SquadWorker[];
  graphNodes: GraphNode[];
  graphEdges: GraphEdge[];
  artifacts: FileArtifact[];
  flags: FlagRecord[];
  webPreview: WebPreviewState;
  executionHistory: ExecutionHistoryItem[];
  updatedAt: string;
}

export interface WorkspaceState {
  activeChallengeId: string;
  challenges: Challenge[];
}
