// What the assistant may say out loud.
//
// The assistant's replies are written for the screen: commands, hex dumps,
// paths, flags. Read aloud they are noise at best and a leak at worst. This is
// the same idea as the "speech only" wrapper in voice-agent tutorials, which
// keeps tool results away from the text-to-speech step: only prose is spoken,
// and anything that belongs on the screen is replaced by a short pointer to it.

/** The longest text spoken for one reply. The rest stays on screen. */
export const SPEAK_LIMIT = 700;

const FENCE = /(?:```|~~~)([a-zA-Z]*)[^\n]*\n([\s\S]*?)(?:```|~~~|$)/g;
const FLAG = /\b[A-Za-z0-9_]{2,32}\{[^{}\n]{1,100}\}/g;
const URL = /\bhttps?:\/\/[^\s)]+/g;
// 16 or more hex digits, or a long base64-looking run: never read these out.
const LONG_VALUE = /(?<![A-Za-z0-9+/_=-])(?:[A-Fa-f0-9]{16,}|[A-Za-z0-9+/_-]{28,}={0,2})(?![A-Za-z0-9+/_-])/g;
const PATH = /(?:^|\s)(?:\/|~\/|\.\/)[^\s]{2,}/g;
const ADDRESS = /\b\d{1,3}(?:\.\d{1,3}){3}(?::\d{1,5})?\b/g;
// A line indented four spaces or a tab that is not a list item: code that was never fenced.
const INDENTED_CODE = /^(?: {4,}|\t)(?![-*+]\s|\d+[.)]\s)\S.*$/gm;
// One bare word, such as a tool name. Anything else in backticks is code and stays on screen.
const BARE_WORD = /^[A-Za-z][A-Za-z0-9_-]{1,20}$/;

// Only an explicit request for the web: "search the web / online / the internet for", "look up online",
// "google", "web search". Everyday phrasing ("find out what this binary does", "search for the flag in the pcap",
// "look up the strings") is a question about the challenge and stays with the chosen model.
const WEB_LEAD = /^\s*(?:(?:please|okay|ok)[\s,]+)?(?:(?:can|could|would) you[\s,]+)?(?:please[\s,]+)?(?:search\s+(?:the\s+web|online|the\s+internet)(?:\s+for)?|look\s+up\s+online(?:\s+for)?|look\s+online\s+for|google|(?:do\s+a\s+)?web\s+search(?:\s+for)?)[\s,:.]+(?=\S)/i;
/** A spoken request to search the web ("search the web for ...", "google ..."). */
export const isWebSearch = (spoken: string): boolean => WEB_LEAD.test(spoken);
/** The question without the "search for". */
export const webQuestion = (spoken: string): string => spoken.replace(WEB_LEAD, '').trim() || spoken;

/** Turn a reply written for the screen into text that is fine to speak. */
export function speakable(reply: string, opts: { pointers?: boolean } = {}): string {
  const pointers = opts.pointers ?? true;
  let hasCommand = false;
  let hasCode = false;

  // Sources are for the screen: never read out.
  reply = reply.replace(/^\s*SRC:.*$/gm, ' ');
  // The app's own note that a suggestion was refused is for the screen: it is never read out, and with the command
  // gone there is nothing "on screen for you to approve".
  reply = reply.replace(/\(The suggested (?:command|desktop action) is not offered:[^)]*\)/g, ' ');
  let text = reply.replace(FENCE, (_all, lang: string) => {
    if (lang === 'run') hasCommand = true;
    else if (lang !== 'open') hasCode = true; // an address to show in the Browser is not code to read out
    return ' ';
  });
  // Code indented four spaces (or a tab) is code too, unless it is a nested list item.
  text = text.replace(INDENTED_CODE, () => {
    hasCode = true;
    return ' ';
  });

  text = text
    // Inline code: short names are fine to say, anything longer stays on screen.
    .replace(/`([^`\n]+)`/g, (_m, code: string) => (BARE_WORD.test(code) ? code : ' something on screen '))
    .replace(FLAG, ' a flag candidate, it is on screen ')
    .replace(URL, ' a link ')
    .replace(PATH, ' a file path ')
    .replace(ADDRESS, ' an address ')
    .replace(LONG_VALUE, ' a long value ')
    // Markdown furniture.
    .replace(/!\[[^\]]*\]\([^)]*\)/g, ' ')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/^\s{0,3}#{1,6}\s+/gm, '')
    .replace(/^\s*(?:[-*+]|\d+[.)])\s+/gm, '')
    .replace(/[*_~>|]+/g, ' ')
    .replace(/\s*\n\s*/g, '. ')
    .replace(/\s+/g, ' ')
    .replace(/(?:\.\s*){2,}/g, '. ')
    .replace(/\s+([.,;:!?])/g, '$1')
    .replace(/^[.\s]+/, '')
    .trim();
  // Nothing sayable is left (a reply of only whitespace or only code).
  if (!/[A-Za-z0-9]/.test(text)) text = '';

  if (text.length > SPEAK_LIMIT) {
    const cut = text.slice(0, SPEAK_LIMIT);
    const end = Math.max(cut.lastIndexOf('. '), cut.lastIndexOf('? '), cut.lastIndexOf('! '));
    text = (end > SPEAK_LIMIT / 2 ? cut.slice(0, end + 1) : cut.replace(/\s+\S*$/, '')) + ' The rest is on screen.';
  }
  if (pointers) {
    if (hasCommand) text = `${text} I suggest a command. It is on screen for you to approve.`.trim();
    else if (hasCode) text = `${text} There is more on screen.`.trim();
  }
  return text;
}

/** The short sentence that points at what is on screen, or '' when everything was spoken. */
export function screenPointer(reply: string): string {
  let hasCommand = false;
  let hasCode = false;
  const rest = reply.replace(FENCE, (_all, lang: string) => {
    if (lang === 'run') hasCommand = true;
    else hasCode = true;
    return ' ';
  });
  if (INDENTED_CODE.test(rest)) hasCode = true;
  INDENTED_CODE.lastIndex = 0;
  if (hasCommand) return 'I suggest a command. It is on screen for you to approve.';
  return hasCode ? 'There is more on screen.' : '';
}

/** Sentences, so speech can start before the whole reply is written. A full stop inside 2.5 or 10.0.0.1 is not an end. */
export function sentences(text: string): string[] {
  return (text.match(/.+?[.!?]+(?=\s|$)|.+$/gs) ?? []).map((s) => s.trim()).filter(Boolean);
}
