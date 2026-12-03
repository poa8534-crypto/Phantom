// Speech while the reply is still being written.
//
// The assistant's reply arrives in pieces. Waiting for all of it before speaking adds seconds of silence;
// a person starts talking as soon as the first sentence is ready. This turns the pieces into sentences,
// each handed out once, the moment it is complete.
//
// Rules, each one a bug found in review:
// - Text is committed by CHARACTER POSITION, never by counting sentences: re-splitting the growing text could
//   move a boundary and make it skip or repeat a sentence.
// - A sentence ends at . ! or ? followed by white space (or a blank line), never at the end of what has arrived
//   so far: "Version 2." may be followed by "5", and "10.0.0." by "1".
// - Nothing is committed while a code block, or a piece of inline code between backticks, is still open, so half
//   a command can never be said.
// - The same prose-only rules as `speakable` apply to every piece.
import { SPEAK_LIMIT, screenPointer, sentences, speakable } from './speakable.ts';

const CLOSED_FENCE = /(?:```|~~~)[\s\S]*?(?:```|~~~)/g;
const FENCE_MARK = /```|~~~/g;
const BOUNDARY = /[.!?]+["')\]]*\s|\n[ \t]*\n/g;

export class ReplyStream {
  private raw = '';
  private committed = 0;
  private spoken = 0; // characters said so far, for the cap
  private capped = false;
  /** True once any piece has arrived. */
  started = false;
  /** How many sentences have been handed out. */
  count = 0;

  /** Add a piece of the reply. Returns the sentences that became complete with it. */
  push(piece: string): string[] {
    this.raw += piece;
    this.started = true;
    return this.take(false);
  }

  /** The reply is complete: whatever is left, then the pointer to what is on screen. `full` is the stored text. */
  finish(full?: string): string[] {
    if (full && full.length > this.raw.length && full.startsWith(this.raw)) this.raw = full;
    const out = this.take(true);
    const taken = out.length; // already counted by take()
    if (this.capped) out.push('The rest is on screen.');
    // A suggestion the app refused is stored as plain text with a note: nothing is waiting for approval, so say nothing.
    const refused = full !== undefined && /\(The suggested (?:command|desktop action) is not offered:/.test(full);
    const pointer = screenPointer(refused ? full : this.raw);
    if (pointer) out.push(...sentences(pointer));
    this.count += out.length - taken;
    return out;
  }

  /** The text that is final: up to an open code block, and not past an unfinished backtick. */
  private limit(): number {
    const marks = [...this.raw.matchAll(FENCE_MARK)].map((m) => m.index ?? 0);
    let end = marks.length % 2 === 1 ? marks[marks.length - 1] : this.raw.length;
    const masked = this.raw.slice(0, end).replace(CLOSED_FENCE, (m) => ' '.repeat(m.length));
    const ticks = [...masked].filter((c) => c === '`').length;
    if (ticks % 2 === 1) end = masked.lastIndexOf('`');
    return end;
  }

  private take(done: boolean): string[] {
    if (this.capped) return [];
    let upto: number;
    if (done) {
      upto = this.raw.length;
    } else {
      const end = this.limit();
      const masked = this.raw.slice(0, end).replace(CLOSED_FENCE, (m) => ' '.repeat(m.length));
      upto = this.committed;
      for (const m of masked.matchAll(BOUNDARY)) {
        const at = (m.index ?? 0) + m[0].length;
        if (at <= end) upto = Math.max(upto, at);
      }
    }
    if (upto <= this.committed) return [];
    const slice = this.raw.slice(this.committed, upto);
    this.committed = upto;
    const out: string[] = [];
    for (const sentence of sentences(speakable(slice, { pointers: false }))) {
      if (this.spoken + sentence.length > SPEAK_LIMIT) {
        this.capped = true; // the rest stays on screen
        break;
      }
      this.spoken += sentence.length + 1;
      out.push(sentence);
    }
    this.count += out.length;
    return out;
  }
}
