// The floating orb: shown at the bottom middle of the screen while you talk with the assistant
// and the app is not in front, so it works over any other application.
import { emit } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useRef, useState } from 'react';
import type { VoiceOrbState } from '../orb/VoiceOrb';
import type { Mood } from './mood';

export interface OverlayState {
  state: VoiceOrbState;
  caption: string;
  /** Subtitles under the floating orb: what was heard, and what is being said. */
  heard?: string;
  said?: string;
  /** False tells the overlay to fade away before its window is hidden. */
  visible?: boolean;
  /** How the last sentence feels: the orb's colour follows it. */
  mood?: Mood;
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
  const wasActive = useRef(false);

  // However the orb got on screen (this window decided to, or the desktop side showed it the instant the phrase
  // was heard), it goes away when the conversation ends.
  useEffect(() => {
    if (wasActive.current && !active) {
      emit('overlay-state', { ...payload, visible: false }).catch(() => {});
      invoke('overlay_hide', { delayMs: 420 }).catch(() => {});
    }
    wasActive.current = active;
  }, [active]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (show) {
      // The window appears with the orb still hidden, then the orb rises into view.
      invoke('overlay_show')
        .catch(() => {})
        .then(() => emit('overlay-state', { ...payload, visible: true }))
        .catch(() => {});
    } else {
      // The orb fades away first; the desktop side hides the window once that has finished.
      emit('overlay-state', { ...payload, visible: false }).catch(() => {});
      invoke('overlay_hide', { delayMs: 420 }).catch(() => {});
    }
  }, [show]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (show) emit('overlay-state', { ...payload, visible: true }).catch(() => {});
  }, [payload.state, payload.caption, payload.heard, payload.said, payload.mood]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** "Go away": the orb is gone this instant, with no fade and no subtitles left behind. */
export function dismissOverlay() {
  emit('overlay-state', { state: 'idle', caption: '', visible: false }).catch(() => {});
  invoke('overlay_hide', { delayMs: 0 }).catch(() => {});
}
