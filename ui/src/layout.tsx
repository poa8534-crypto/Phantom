import { useCallback, useEffect, useRef, useState } from 'react';

/** A number kept in localStorage (width of a panel). Works without storage. */
export function usePersistentNumber(key: string, initial: number, min: number, max: number) {
  const clamp = useCallback((n: number) => Math.min(max, Math.max(min, n)), [min, max]);
  const [value, setValue] = useState(() => {
    try {
      const saved = Number(localStorage.getItem(key));
      if (saved > 0) return Math.min(max, Math.max(min, saved));
    } catch {
      /* storage unavailable */
    }
    return initial;
  });
  const set = useCallback(
    (next: number | ((old: number) => number)) =>
      setValue((old) => {
        const n = clamp(typeof next === 'function' ? next(old) : next);
        try {
          localStorage.setItem(key, String(Math.round(n)));
        } catch {
          /* storage unavailable */
        }
        return n;
      }),
    [clamp, key],
  );
  return [value, set] as const;
}

/** A boolean kept in localStorage. */
export function usePersistentFlag(key: string, initial: boolean) {
  const [value, setValue] = useState(() => {
    try {
      const saved = localStorage.getItem(key);
      if (saved === '1') return true;
      if (saved === '0') return false;
    } catch {
      /* storage unavailable */
    }
    return initial;
  });
  const set = useCallback(
    (next: boolean | ((old: boolean) => boolean)) =>
      setValue((old) => {
        const n = typeof next === 'function' ? next(old) : next;
        try {
          localStorage.setItem(key, n ? '1' : '0');
        } catch {
          /* storage unavailable */
        }
        return n;
      }),
    [key],
  );
  return [value, set] as const;
}

/** A thin vertical bar between two panels. Drag it to resize. */
export function ResizeHandle({ onDrag, label }: { onDrag: (dx: number) => void; label: string }) {
  const [active, setActive] = useState(false);
  const last = useRef(0);
  const drag = useRef(onDrag);
  drag.current = onDrag;

  useEffect(() => {
    if (!active) return;
    const move = (e: MouseEvent) => {
      drag.current(e.clientX - last.current);
      last.current = e.clientX;
    };
    const up = () => setActive(false);
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
    return () => {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
  }, [active]);

  return (
    <>
    {active && <div data-covers className="fixed inset-0 z-[70] cursor-col-resize" />}
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      onMouseDown={(e) => {
        last.current = e.clientX;
        setActive(true);
        e.preventDefault();
      }}
      className={`relative z-30 w-1 shrink-0 cursor-col-resize transition-colors ${
        active ? 'bg-emerald-500/60' : 'bg-transparent hover:bg-emerald-500/30'
      }`}
    />
    </>
  );
}
