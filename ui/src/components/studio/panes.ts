// What the right panel can show.
import { Activity, Flag, FolderOpen, Globe, ListChecks, ScanSearch, Send, SquareTerminal, type LucideIcon } from 'lucide-react';
import type { StudioTab } from '../../types';

export const PANES: { id: StudioTab; label: string; icon: LucideIcon; keys?: string }[] = [
  { id: 'browser', label: 'Browser', icon: Globe, keys: 'Ctrl+Shift+B' },
  { id: 'graphs', label: 'Files', icon: FolderOpen, keys: 'Ctrl+Shift+F' },
  { id: 'shell', label: 'Terminal', icon: SquareTerminal, keys: 'Ctrl+`' },
  { id: 'investigate', label: 'Investigate', icon: ListChecks },
  { id: 'terminal', label: 'Runs', icon: Activity },
  { id: 'requests', label: 'Request lab', icon: Send },
  { id: 'page', label: 'Page analysis', icon: ScanSearch },
  { id: 'flags', label: 'Flags and notes', icon: Flag },
];

/** The pane a keyboard shortcut asks for. */
export function paneForKey(e: { ctrlKey: boolean; shiftKey: boolean; code: string }): StudioTab | null {
  if (!e.ctrlKey) return null;
  if (e.shiftKey && e.code === 'KeyB') return 'browser';
  if (e.shiftKey && e.code === 'KeyF') return 'graphs';
  if (!e.shiftKey && e.code === 'Backquote') return 'shell';
  return null;
}
