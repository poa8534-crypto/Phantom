// The microphone chosen on the voice screen. Sent with every request to listen, so a
// restarted voice engine needs no telling. Empty: it picks one, a headset first.
const KEY = 'ctfdeck.mic';

export function savedMic(): string {
  try {
    return localStorage.getItem(KEY) ?? '';
  } catch {
    return '';
  }
}

export function saveMic(name: string) {
  try {
    localStorage.setItem(KEY, name);
  } catch {
    /* not kept */
  }
}
