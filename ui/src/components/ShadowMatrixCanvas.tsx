import { useEffect, useRef } from 'react';
import type { ThemeMode } from '../types';
import { animate } from './animate';

interface ShadowMatrixCanvasProps {
  theme: ThemeMode;
}

export function ShadowMatrixCanvas({ theme }: ShadowMatrixCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const themeRef = useRef<ThemeMode>(theme);
  themeRef.current = theme;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let width = (canvas.width = window.innerWidth);
    let height = (canvas.height = window.innerHeight);

    const fontSize = 15;
    let columns = Math.floor(width / fontSize);
    let drops = Array.from({ length: columns }, () => Math.random() * -60);
    let speeds = Array.from({ length: columns }, () => 0.45 + Math.random() * 0.65);

    const onResize = () => {
      const nextW = window.innerWidth;
      const nextH = window.innerHeight;
      if (nextW === width && nextH === height) return;
      width = canvas.width = nextW;
      height = canvas.height = nextH;
      columns = Math.floor(width / fontSize);
      drops = Array.from({ length: columns }, (_, i) => drops[i] ?? Math.random() * -60);
      speeds = Array.from({ length: columns }, (_, i) => speeds[i] ?? 0.45 + Math.random() * 0.65);
    };
    window.addEventListener('resize', onResize);


    function renderLoop() {
      if (!ctx) return;
      const isLight = themeRef.current === 'light';

      ctx.fillStyle = isLight ? 'rgba(248, 250, 252, 0.24)' : 'rgba(3, 5, 4, 0.16)';
      ctx.fillRect(0, 0, width, height);

      ctx.font = `600 ${fontSize}px "JetBrains Mono", monospace`;
      for (let i = 0; i < columns; i++) {
        const x = i * fontSize;
        const y = drops[i] * fontSize;

        const bit = ((i + Math.floor(drops[i])) & 1) === 0 ? '0' : '1';
        if (isLight) {
          ctx.fillStyle = 'rgba(16, 185, 129, 0.12)';
          ctx.shadowBlur = 0;
        } else if ((i + Math.floor(drops[i])) % 5 === 0) {
          ctx.fillStyle = '#D1FAE5';
          ctx.shadowColor = '#10B981';
          ctx.shadowBlur = 0;
        } else {
          ctx.fillStyle = i % 2 === 0 ? '#10B981' : '#059669';
          ctx.shadowBlur = 0;
        }

        ctx.fillText(bit, x, y);
        ctx.shadowBlur = 0;

        if (y > height && Math.random() > 0.975) {
          drops[i] = 0;
        }
        drops[i] += speeds[i] * 2;
      }
    }

    const stop = animate(renderLoop);

    return () => {
      stop();
      window.removeEventListener('resize', onResize);
    };
  }, []);

  return (
    <>
      <canvas
        ref={canvasRef}
        className="fixed inset-0 w-full h-full z-0 pointer-events-none"
      />
      {theme === 'dark' && (
        <div className="fixed inset-0 z-0 pointer-events-none crt-overlay opacity-60" />
      )}
    </>
  );
}
