// How a sentence feels, so it can be said that way and the orb can show it.
//
// There is no emotion control in the voice model (it takes a voice and a speed), so the tone comes from what
// can be controlled honestly: the pace, and the colour of the orb. Plain rules on the wording: nothing here
// is sent anywhere, and nothing it decides can change what is said or run.

export type Mood = 'calm' | 'upbeat' | 'careful' | 'sorry' | 'curious';

const RULES: [Mood, RegExp][] = [
  ['sorry', /\b(sorry|apolog\w*|unfortunately|couldn'?t|could not|failed|didn'?t work|doesn'?t work|can'?t|cannot)\b/i],
  ['careful', /\b(careful|warning|be sure|make sure|danger\w*|risky|destructive|only against|in scope|authori[sz]ed|do not|don'?t)\b/i],
  ['upbeat', /!|\b(great|nice|good news|found it|success\w*|solved|got it|there it is|well done|perfect|excellent|nice work)\b/i],
  ['curious', /\?\s*$/],
];

export function moodOf(sentence: string): Mood {
  for (const [mood, rule] of RULES) if (rule.test(sentence)) return mood;
  return 'calm';
}

/** Speaking pace for each mood: brighter is a little quicker, careful and sorry a little slower. */
export const SPEED: Record<Mood, number> = { calm: 1.0, upbeat: 1.06, careful: 0.94, sorry: 0.92, curious: 1.0 };

/** The pitch for each mood (the worker also moves the pitch along each sentence): brighter is a little higher. */
export const PITCH: Record<Mood, number> = { calm: 1.0, upbeat: 1.04, careful: 0.98, sorry: 0.97, curious: 1.02 };

export type PaceIntent = 'faster' | 'slower' | 'normal';

// A pace change only when the WHOLE utterance is a command to the assistant, or a complaint about its pace.
// Questions and sentences that merely mention speed ("how can I speed up hashcat", "is AES faster than RSA") go
// to the model. The cases are in pace-cases.json, shared with Phantom Voice (its tests/speed_cases.json): keep both
// copies, and this grammar, the same as phantom_voice/app.py.
const VERB = '(?:talk|speak|go|read|say it)';
const FAST = '(?:faster|quicker|more quickly)';
const SLOW = '(?:slower|more slowly|slowly)';
const COMMANDS: [RegExp, PaceIntent][] = [
  [new RegExp(`^(?:(?:${VERB} )?${FAST}|speed (?:it )?up|hurry(?: up)?|pick up the pace)$`), 'faster'],
  [new RegExp(`^(?:(?:${VERB} )?${SLOW}|slow (?:it )?down)$`), 'slower'],
  [/^(?:(?:(?:go )?back to )?(?:your )?(?:normal|regular|usual|default) (?:speed|pace)|(?:talk|speak) normally)$/, 'normal'],
];
// "You talk too fast", "don't talk so fast", "why are you talking so fast": the opposite of what is said.
const COMPLAINT = /^(?:you|you're|you are|why are you|don't|do not|stop) (?:talk|speak|read)(?:ing|s)? (?:too|so) (fast|quick|quickly|slow|slowly)$/;
const LEAD = /^(?:okay|ok|alright|hey|so|um|uh|phantom|jarvis|please|can you|could you|would you|will you) /;
const TAIL = / (?:please|now|for me|thanks|thank you)$/;
const SOFT = /\b(?:a little bit|a little|a bit|slightly|much|way|a lot|really|more|just|even)\b(?! (?:quickly|slowly))/g;

/** "Talk faster", "slow down", "normal speed", "you talk too fast": a spoken request about the pace, handled here,
 * not by the model. Null for anything else, including questions that only mention speed. */
export function paceIntent(spoken: string): PaceIntent | null {
  let t = spoken.toLowerCase().replace(/\u2019/g, "'").replace(/[^a-z' ]+/g, ' ').replace(/\s+/g, ' ').trim();
  if (!t || t.length > 60) return null;
  for (let i = 0; i < 3; i++) t = t.replace(LEAD, '').replace(TAIL, '');
  const complaint = COMPLAINT.exec(t);
  if (complaint) return complaint[1].startsWith('fast') || complaint[1].startsWith('quick') ? 'slower' : 'faster';
  t = t.replace(SOFT, ' ').replace(/\s+/g, ' ').trim();
  for (const [pattern, intent] of COMMANDS) if (pattern.test(t)) return intent;
  return null;
}

/** The next pace after a request: steps of 15 percent, from 0.7 to 1.6. */
export function nextPace(pace: number, intent: PaceIntent): number {
  const next = intent === 'normal' ? 1 : pace * (intent === 'faster' ? 1.15 : 1 / 1.15);
  return Math.round(Math.min(1.6, Math.max(0.7, next)) * 100) / 100;
}

/** The orb's two colours for each mood. */
export const TINT: Record<Mood, [string, string]> = {
  calm: ['#6ee7b7', '#7dd3fc'],
  upbeat: ['#fcd34d', '#6ee7b7'],
  careful: ['#fbbf24', '#fb923c'],
  sorry: ['#c4b5fd', '#93c5fd'],
  curious: ['#7dd3fc', '#a5b4fc'],
};

/** A short sound to make while the answer is being worked out, so there is never dead air. */
export const ACKNOWLEDGEMENTS = ['Let me see.', 'One moment.', 'Okay, let me look.', 'Hmm, let me think.'];
