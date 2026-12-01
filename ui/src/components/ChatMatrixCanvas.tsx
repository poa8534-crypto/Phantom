import { useEffect, useRef } from 'react';
import type { ThemeMode } from '../types';
import { animate } from './animate';

interface ChatMatrixCanvasProps {
  theme: ThemeMode;
}

export function ChatMatrixCanvas({ theme }: ChatMatrixCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const themeRef = useRef<ThemeMode>(theme);
  themeRef.current = theme;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const parent = canvas.parentElement;
    if (!parent) return;

    let width = (canvas.width = parent.clientWidth || 500);
    let height = (canvas.height = parent.clientHeight || 800);

    const fontSize = 14;
    let columns = Math.floor(width / fontSize);
    let drops = Array.from({ length: columns }, () => Math.random() * -40);
    let speeds = Array.from({ length: columns }, () => 0.4 + Math.random() * 0.55);

    const ro = new ResizeObserver(() => {
      const nextW = parent.clientWidth;
      const nextH = parent.clientHeight;
      if (!nextW || !nextH || (nextW === width && nextH === height)) return;
      width = canvas.width = nextW;
      height = canvas.height = nextH;
      columns = Math.floor(width / fontSize);
      drops = Array.from({ length: columns }, (_, i) => drops[i] ?? Math.random() * -40);
      speeds = Array.from({ length: columns }, (_, i) => speeds[i] ?? 0.4 + Math.random() * 0.55);
    });
    ro.observe(parent);


    function loopChatMatrix() {
      if (!ctx) return;
      const isLight = themeRef.current === 'light';
      ctx.fillStyle = isLight ? 'rgba(248, 250, 252, 0.28)' : 'rgba(3, 6, 4, 0.17)';
      ctx.fillRect(0, 0, width, height);

      ctx.font = `600 ${fontSize}px "JetBrains Mono", monospace`;
      for (let i = 0; i < columns; i++) {
        const x = i * fontSize;
        const y = drops[i] * fontSize;
        const bit = ((i + Math.floor(drops[i])) & 1) === 0 ? '0' : '1';

        if (isLight) {
          ctx.fillStyle = 'rgba(16, 185, 129, 0.14)';
          ctx.shadowBlur = 0;
        } else if ((i + Math.floor(drops[i])) % 4 === 0) {
          ctx.fillStyle = '#D1FAE5';
          ctx.shadowColor = '#10B981';
          ctx.shadowBlur = 0;
        } else {
          ctx.fillStyle = i % 2 === 0 ? '#22C55E' : '#10B981';
          ctx.shadowBlur = 0;
        }

        ctx.fillText(bit, x, y);
        ctx.shadowBlur = 0;

        if (y > height && Math.random() > 0.97) {
          drops[i] = 0;
        }
        drops[i] += speeds[i] * 2;
      }
    }

    const stop = animate(loopChatMatrix);

    return () => {
      stop();
      ro.disconnect();
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      className="absolute inset-0 w-full h-full z-0 pointer-events-none"
    />
  );
}
