import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { authApi, quietVoice } from './authApi';
import { LockScreen } from './LockScreen';
import { onLockChange, shouldReport, type AuthStatus } from './lockState';

/** How often the lock is looked at: catches the idle timeout and a lock by the guard. Not activity. */
const POLL_MS = 3_000;

/**
 * Shows the app only while it is unlocked. While locked the app is unmounted, so none of its data stays on
 * screen or in memory of the page, and nothing it was listening to (replies, voice) reaches anything.
 * Rust enforces the lock; this is only what the window shows.
 */
export function AuthGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<AuthStatus | null>(null);
  const [unreachable, setUnreachable] = useState<string | null>(null);
  const wasUnlocked = useRef(false);
  const lastReport = useRef(0);

  const refresh = useCallback(() => {
    authApi
      .status()
      .then((s) => {
        setStatus(s);
        setUnreachable(null);
      })
      .catch((e) => setUnreachable(String(e)));
  }, []);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, POLL_MS);
    const stop = onLockChange(refresh);
    return () => {
      clearInterval(timer);
      stop();
    };
  }, [refresh]);

  const unlocked = status?.state === 'unlocked';

  // Leaving the unlocked state: stop what the voice was doing.
  useEffect(() => {
    if (wasUnlocked.current && !unlocked) quietVoice();
    wasUnlocked.current = unlocked;
  }, [unlocked]);

  // Real input keeps it open; Ctrl+Shift+L locks at once.
  useEffect(() => {
    if (!unlocked) return;
    lastReport.current = Date.now();
    const input = () => {
      const now = Date.now();
      if (!shouldReport(lastReport.current, now)) return;
      lastReport.current = now;
      authApi.activity().catch(refresh);
    };
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        authApi.lock().catch(() => {});
        return;
      }
      input();
    };
    const events = ['pointerdown', 'pointermove', 'wheel', 'touchstart'] as const;
    window.addEventListener('keydown', key, true);
    for (const e of events) window.addEventListener(e, input, { capture: true, passive: true });
    return () => {
      window.removeEventListener('keydown', key, true);
      for (const e of events) window.removeEventListener(e, input, { capture: true });
    };
  }, [unlocked, refresh]);

  if (unlocked) return <>{children}</>;
  if (!status) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-[#07090a] text-xs text-slate-500">
        {unreachable ? `Phantom's backend is not reachable: ${unreachable}` : 'Starting…'}
      </div>
    );
  }
  return <LockScreen status={status} onStatus={setStatus} />;
}
