// The right side: five tools. Some hold more than one view; a view is what the app asks to see.
// IDs W1 to W5 are in docs/ui/UI_MAP.md.
import type { StudioTab } from '../../types';

export interface Tool {
  id: 'browser' | 'terminal' | 'plan' | 'notes';
  label: string;
  views: { id: StudioTab; label: string }[];
}

export const TOOLS: Tool[] = [
  {
    id: 'browser',
    label: 'Browser',
    views: [
      { id: 'browser', label: 'Page' },
      { id: 'requests', label: 'Request' },
    ],
  },
  {
    id: 'terminal',
    label: 'Terminal',
    views: [
      { id: 'shell', label: 'Shell' },
      { id: 'terminal', label: 'History' },
    ],
  },
  { id: 'plan', label: 'Plan', views: [{ id: 'investigate', label: 'Plan' }] },
  { id: 'notes', label: 'Flags', views: [{ id: 'flags', label: 'Flags' }] },
];

/** The tool a view belongs to. */
export function toolOf(view: StudioTab): Tool {
  return TOOLS.find((t) => t.views.some((v) => v.id === view)) ?? TOOLS[0];
}

/** The view a keyboard shortcut asks for. */
export function paneForKey(e: { ctrlKey: boolean; shiftKey: boolean; code: string }): StudioTab | null {
  if (!e.ctrlKey) return null;
  if (e.shiftKey && e.code === 'KeyB') return 'browser';
  if (!e.shiftKey && e.code === 'Backquote') return 'shell';
  return null;
}
