/** "Open this link in the in-browser tool": the app does it itself, without asking a model, which cannot open anything. */
export function openIntent(text: string, target: string): string | null {
  const verb = /\b(open|go to|visit|browse|show me|load|navigate to|pull up)\b/i;
  if (!verb.test(text)) return null;
  const url = text.match(/\bhttps?:\/\/[^\s<>"'`)]+/i)?.[0] ?? text.match(/\bwww\.[^\s<>"'`)]+/i)?.[0];
  const aboutBrowser = /\b(in-?\s?brows(?:er|wer)|browser|link|site|website|web page|webpage|page|url|target)\b/i.test(text);
  const found = url ?? (aboutBrowser && /^https?:\/\//i.test(target) ? target : null);
  if (!found) return null;
  // A question about a link is not a request to open it ("how do I open a link in Burp?").
  if (/^\s*(how|what|why|can you explain)\b/i.test(text)) return null;
  const clean = found.replace(/[.,;:!?]+$/, '');
  return /^www\./i.test(clean) ? `http://${clean}` : clean;
}
