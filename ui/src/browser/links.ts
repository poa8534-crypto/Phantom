// Web addresses inside a message, so they can be opened in the browser panel.

export type Piece = { text: string; link: boolean };

const ADDRESS = /https?:\/\/[^\s<>"'`]+/g;

/** Punctuation that ends a sentence, not an address. A `)` or `]` stays only if it has a partner. */
function trimmed(url: string): string {
  let end = url.length;
  while (end > 0) {
    const last = url[end - 1];
    const head = url.slice(0, end);
    const unmatched = (open: string) => head.split(open).length < head.split(last).length;
    if ('.,;:!?*'.includes(last) || (last === ')' && unmatched('(')) || (last === ']' && unmatched('['))) end -= 1;
    else break;
  }
  return url.slice(0, end);
}

/** `text` cut into plain pieces and addresses. Joined again they are `text`. */
export function pieces(text: string): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const match of text.matchAll(ADDRESS)) {
    const url = trimmed(match[0]);
    if (!/^https?:\/\/./.test(url)) continue;
    if (match.index > at) out.push({ text: text.slice(at, match.index), link: false });
    out.push({ text: url, link: true });
    at = match.index + url.length;
  }
  if (at < text.length) out.push({ text: text.slice(at), link: false });
  return out;
}
