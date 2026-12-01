// Speech while the reply is still being written.
//
// The assistant's reply arrives in pieces. Waiting for all of it before speaking adds seconds of silence;
// a person starts talking as soon as the first sentence is ready. This turns the pieces into sentences,
// each handed out once, the moment it is complete, with the same "only prose is spoken" rules as
// `speakable` (nothing inside a code block, no commands, paths or flags), and never from inside a code
// block that is still open, because the command in it may be only half written.
import { sentences, speakable } from './speakable.ts';

const FENCE = /```|~~~/g;

/** Text up to the start of a code block that has not been closed yet. */
function beforeOpenFence(raw: string): string {
  const marks = [...raw.matchAll(FENCE)].map((m) => m.index ?? 0);
  return marks.length % 2 === 1 ? raw.slice(0, marks[marks.length - 1]) : raw;
}

export class ReplyStream {
  private raw = '';
  private handed = 0;
  /** True once any piece has arrived. */
  started = false;
  /** How many sentences have been handed out. */
  get count(): number {
    return this.handed;
  }

  /** Add a piece of the reply. Returns the sentences that became complete with it. */
  push(piece: string): string[] {
    this.raw += piece;
    this.started = true;
    return this.take(false);
  }

  /** The reply is complete: whatever is left, including the pointer to what is on screen. */
  finish(): string[] {
    return this.take(true);
  }

  private take(done: boolean): string[] {
    const text = done ? this.raw : beforeOpenFence(this.raw);
    const all = sentences(speakable(text, { pointers: done }));
    // The last sentence may still be growing, unless the reply is over.
    const ready = done || /[.!?]["')\]]?\s*$/.test(speakable(text, { pointers: false })) ? all : all.slice(0, -1);
    const next = ready.slice(this.handed);
    this.handed = Math.max(this.handed, ready.length);
    return next;
  }
}
