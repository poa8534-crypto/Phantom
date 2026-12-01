// The floating orb: shown at the bottom middle of the screen while you talk with the assistant
// and the app is not in front, so it works over any other application.
import { emit } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState } from 'react';
import type { VoiceOrbState } from '../orb/VoiceOrb';

export interface OverlayState {
  state: VoiceOrbState;
  caption: string;
  /** What was heard, shown under the orb. */
  text?: string;
}

/**
 * Shows the overlay while `active` and this window is not the one in use; the in-app stage
 * covers the other case. The overlay is its own window, so it is told what to show.
 */
export function useOverlay(active: boolean, payload: OverlayState) {
  const [focused, setFocused] = useState(true);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    try {
      const win = getCurrentWindow();
      win.isFocused().then(setFocused).catch(() => {});
      win
        .onFocusChanged(({ payload: f }) => setFocused(f))
        .then((f) => {
          unlisten = f;
        })
        .catch(() => {});
    } catch {
      /* not the desktop app */
    }
    return () => unlisten?.();
  }, []);

  const show = active && !focused;

  useEffect(() => {
    invoke(show ? 'overlay_show' : 'overlay_hide').catch(() => {});
  }, [show]);

  useEffect(() => {
    if (show) emit('overlay-state', payload).catch(() => {});
  }, [show, payload.state, payload.caption, payload.text]); // eslint-disable-line react-hooks/exhaustive-deps
}
