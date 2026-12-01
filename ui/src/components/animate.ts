// A slow, shared-cost animation loop for the backgrounds.
const FRAME_MS = 80; // about 12 frames a second

/** Call `draw` regularly, but not while the window is hidden or in the background. */
export function animate(draw: () => void): () => void {
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  draw();
  if (still) return () => {};
  const timer = setInterval(() => {
    if (!document.hidden && document.hasFocus()) draw();
  }, FRAME_MS);
  return () => clearInterval(timer);
}
