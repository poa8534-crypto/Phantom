/** The app's own closing note, "(The suggested command is not offered: ...)", split from the answer it follows. */
export function splitNotice(text: string): { body: string; notice: string } {
  const m = /\n+\(((?:[^()]|\([^()]*\))+)\)\s*$/.exec(text);
  if (!m || m.index === 0) return { body: text, notice: '' };
  return { body: text.slice(0, m.index).trimEnd(), notice: m[1].trim() };
}
