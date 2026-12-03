/** Which chat is being worked on right now. It is the one that was in front when the work began, and it stays that
 *  chat even if you open another while it runs. Nothing is working: none. */
export function nextBusyId(previous: string | null, busyNow: boolean, activeId: string): string | null {
  if (!busyNow) return null;
  return previous ?? (activeId || null);
}
