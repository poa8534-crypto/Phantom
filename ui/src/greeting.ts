/** The line on the first screen: a full greeting the first time each day, "Welcome back" after that. */
export function greetingFor(now: Date, lastGreeted: string | null): { text: string; day: string } {
  const day = now.toDateString();
  if (lastGreeted === day) return { text: 'Welcome back. What are we solving?', day };
  const hour = now.getHours();
  const part = hour < 5 ? 'Late night' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';
  return { text: `${part}. Ready when you are. What are we solving?`, day };
}

let shown: string | null = null;

/** Chosen once per launch and kept, so the line does not change while the app is open. */
export function launchGreeting(): string {
  if (shown) return shown;
  let last: string | null = null;
  try {
    last = localStorage.getItem('ctfdeck.greeted');
  } catch {
    // Storage is unavailable: greet in full.
  }
  const g = greetingFor(new Date(), last);
  try {
    localStorage.setItem('ctfdeck.greeted', g.day);
  } catch {
    // Not remembered; the next launch greets in full again.
  }
  shown = g.text;
  return shown;
}
