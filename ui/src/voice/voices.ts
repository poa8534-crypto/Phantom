// The speaking voice, chosen in Settings. Sent with every sentence, so a restarted
// worker needs no telling. Only the English voices of Kokoro are offered.
const KEY = 'ctfdeck.voiceName';

export const DEFAULT_VOICE = 'af_bella';

const NAMES = [
  'af_alloy', 'af_aoede', 'af_bella', 'af_heart', 'af_jessica', 'af_kore', 'af_nicole', 'af_nova', 'af_river', 'af_sarah', 'af_sky',
  'am_adam', 'am_echo', 'am_eric', 'am_fenrir', 'am_liam', 'am_michael', 'am_onyx', 'am_puck', 'am_santa',
  'bf_alice', 'bf_emma', 'bf_isabella', 'bf_lily', 'bm_daniel', 'bm_fable', 'bm_george', 'bm_lewis',
];

/** "bf_emma" reads as "Emma, British woman". */
export const VOICES = NAMES.map((id) => {
  const name = id.slice(3);
  const who = `${id[0] === 'b' ? 'British' : 'American'} ${id[1] === 'f' ? 'woman' : 'man'}`;
  return { id, label: `${name[0].toUpperCase()}${name.slice(1)}, ${who}` };
});

export function savedVoice(): string {
  try {
    const name = localStorage.getItem(KEY);
    return name && NAMES.includes(name) ? name : DEFAULT_VOICE;
  } catch {
    return DEFAULT_VOICE;
  }
}

export function saveVoice(name: string) {
  try {
    localStorage.setItem(KEY, name);
  } catch {
    /* not kept */
  }
}
