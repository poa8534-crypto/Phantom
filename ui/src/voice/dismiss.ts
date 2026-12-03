// "Go away": a spoken request to dismiss the assistant, handled here at once, without asking the model (which would only
// answer with an explanation). Whole utterances only, so "go away from the sun" or "stop the music" are left alone.
// "Turn yourself off" is treated the same way here: the app stays open, the voice stops listening and hides.
// Generated from phantom-voice's commands.py so both assistants understand the same phrases.

const LEAD = new RegExp("^(?:(?:hey|ok|okay|hi|yo)[, ]+)?(?:jarvis|phantom)\\b[, ]*|^(?:(?:ok|okay|alright|right|so|and|well|now|please|thanks|thank you|thank you very much|cool|great|nice)[, ]+)+", 'i');
const TAIL = new RegExp("(?:[, ]+(?:please|now|for now|for today|for the moment|thanks|thank you|jarvis|phantom|okay|ok|buddy|mate|man|dude|you|then|right now|already|will you|would you|could you|can you|pal|ma'am|sir))+$", 'i');
const DISMISS = new RegExp("^(?:go away|go away now|go back to sleep|go to sleep|go sleep|go hide|go home|go rest|you can go|you may go|you can leave|you can go now|off you go|run along|get going|dismiss|dismiss yourself|dismissed|you are dismissed|you re dismissed|leave|leave me|leave me alone|leave now|get out|get lost|scram|shoo|beat it|buzz off|clear off|back off|step back|stand down|stand by|vanish|disappear|hide|hide yourself|hide now|close yourself|close|close up|minimi[sz]e|minimi[sz]e yourself|sleep|sleep mode|stop|stop it|stop talking|stop listening|stop that|enough|that is enough|that s enough|enough now|that will do|that would do|that would be all|that would be it|that ll do|that d do|that s all|that is all|that will be all|that ll be all|that s all for now|that s it for now|that is it for now|that s all i need|that s all i needed|i m done|i am done|we re done|we are done|i m good|i am good|i m all set|all set|all done|nothing else|nothing more|never mind|nevermind|forget it|forget that|drop it|cancel|cancel that|skip it|leave it|be quiet|quiet|quiet now|be silent|silence|hush|shush|shut up|zip it|pipe down|keep quiet|stay quiet|stay silent|not now|later|see you later|see you|see ya|catch you later|talk to you later|talk later|cya|bye|bye bye|goodbye|good bye|farewell|good night|goodnight|night night|take a break|take five|take a rest|rest now|relax|i don t need you|i don t need you now|you re done|you are done|we can stop|let s stop|let s stop here|that s enough for now|done for now|done for today|call it a day|turn away|go away for now|go away for a while|get away|move along|off|out|away|begone|be gone)$");
const QUIT = new RegExp("^(?:(?:turn|switch|power|shut|close|kill|stop|end|exit|quit|terminate|disable|deactivate|log) (?:(?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this) )?(?:off|down|out|away)(?: (?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this))?|(?:shut|close|turn|switch|power) (?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this) (?:off|down)|(?:quit|exit|terminate|kill|end|close|disable|deactivate|stop) (?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this)|quit|exit|quit now|exit now|shut down|shutdown|power off|turn off|switch off|shut off|die|go offline|go off|stop running|stop working|stay off|don t listen anymore|turn off completely|(?:turn|switch|shut) (?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this) (?:off|down) (?:completely|for good|totally|entirely)|(?:turn|switch|shut) (?:off|down) (?:yourself|your self|phantom|jarvis|phantom voice|the assistant|the voice assistant|the voice|voice|the app|this app|the orb|this)(?: completely)?)$");
const NOT_SELF = new RegExp("\\b(?:computer|pc|laptop|machine|system|system|wifi|wi fi|bluetooth|screen|monitor|display|music|player|volume|sound|light|lights|tv|network|internet)\\b");
const REQUEST = new RegExp("^(?:(?:i|we) (?:said to|said|told you to|told you|asked you to|want you to|need you to|would like you to|d like you to|just said|already said)|(?:you|u) (?:should|can|could|may|need to|have to|must|better)|(?:can|could|would|will) you(?: please| just)?|please|just|simply|kindly|go ahead and|why don t you|hey|oh|ugh|ok|okay|come on|enough|so|well|and|now|then|again|yes|yeah|no)\\b[, ]*", 'i');
const ENDING = new RegExp("[, ]*(?:already|again|right now|right away|immediately|at once|please|now|for now|for me|thanks|thank you|okay|ok|man|dude|buddy|jarvis|phantom)$", 'i');

function norm(text: string, tail: boolean): string {
  let t = text.toLowerCase().replace(/\u2019/g, "'").replace(/[^\w\s']/g, ' ').replace(/\s+/g, ' ').trim();
  for (let i = 0; i < 3; i++) t = t.replace(LEAD, '').trim();
  for (let i = 0; i < (tail ? 2 : 0); i++) t = t.replace(TAIL, '').trim();
  return t;
}

// Short phrases that are also the natural answer to a question she just asked ("Should I go ahead?" "no", "never mind",
// "not now"). Right after a question of hers they are answers, not a dismissal.
const AMBIGUOUS = /^(?:no|nope|nah|stop|stop it|stop that|cancel|cancel that|never ?mind|forget it|forget that|drop it|skip it|leave it|not now|later|enough|that will do|that ll do|i m good|i am good|nothing else|nothing more)$/;

/** True when the whole utterance means "go away" / "dismiss yourself" / "turn yourself off".
 *  `afterQuestion`: her last sentence was a question, so a short "no" / "never mind" / "cancel" answers it instead. */
export function dismissIntent(spoken: string, afterQuestion = false): boolean {
  if (!spoken || spoken.length > 120) return false;
  const forms: string[] = [];
  for (const tail of [false, true]) { // "close phantom" must not lose "phantom", "not now" must not lose "now"
    const t = norm(spoken, tail).replace(/'/g, ' ').replace(/\s+/g, ' ').trim();
    if (!t || t.split(' ').length > 12 || NOT_SELF.test(t)) continue;
    forms.push(t);
    if (t.endsWith('s') && !t.endsWith('ss')) forms.push(t.slice(0, -1)); // the speech model sometimes adds an s
    let u = t; // the same with the request wrapper and ending taken off
    for (let i = 0; i < 3; i++) u = u.replace(REQUEST, '').trim();
    for (let i = 0; i < 3; i++) u = u.replace(ENDING, '').trim();
    if (u && u !== t) forms.push(u);
  }
  const hit = forms.filter((t) => QUIT.test(t) || DISMISS.test(t));
  if (!hit.length) return false;
  return !(afterQuestion && hit.every((t) => AMBIGUOUS.test(t)));
}
