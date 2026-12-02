// The dotted sphere of the voice screen, ported as it is from the owner's design
// (ambient_voice_assistant_interface.html): same rings, colours, motion and drag to rotate.
import { useEffect, useRef } from 'react';

export type SphereState = 'connecting' | 'listening' | 'speaking';

interface Dot {
  x: number;
  y: number;
  z: number;
  phi: number;
  theta: number;
}

function rings(): Dot[] {
  const dots: Dot[] = [];
  const count = 17;
  for (let r = 0; r < count; r++) {
    const phi = 0.08 + (r / (count - 1)) * (Math.PI * 0.78);
    const radius = Math.sin(phi);
    const y = -Math.cos(phi);
    const n = Math.max(6, Math.round(radius * 38));
    for (let i = 0; i < n; i++) {
      const theta = (i / n) * Math.PI * 2 + (r % 2) * 0.12;
      dots.push({ x: radius * Math.cos(theta), y, z: radius * Math.sin(theta), phi, theta });
    }
  }
  return dots;
}

interface Props {
  state: SphereState;
  muted: boolean;
  dark: boolean;
  /** Width and height in CSS pixels. */
  size: number;
}

export function ParticleSphere({ state, muted, dark, size }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  // Read inside the animation without restarting it.
  const now = useRef({ state, muted, dark });
  now.current = { state, muted, dark };
  const motion = useRef({ rotY: 0, rotX: 0.22, velY: 0.0045, dragging: false, x: 0, y: 0, time: 0 });

  useEffect(() => {
    const node = canvas.current;
    const ctx = node?.getContext('2d');
    if (!node || !ctx) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    node.width = size * dpr;
    node.height = size * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const dots = rings();
    let frame = 0;

    const draw = () => {
      const m = motion.current;
      const { state, muted, dark } = now.current;
      m.time += 0.025;
      ctx.clearRect(0, 0, size, size);
      const cx = size / 2;
      const cy = size * 0.51;
      const base = size * 0.34;

      let speed = 0.004;
      let amp = 0.025;
      let freq = 3.0;
      let pulse = 1.0;
      if (muted) {
        speed = 0.0015;
        amp = 0.008;
        pulse = 0.96;
      } else if (state === 'connecting') {
        speed = 0.0065;
        amp = 0.032;
        freq = 4.0;
        pulse = 0.98 + Math.sin(m.time * 1.4) * 0.02;
      } else if (state === 'listening') {
        speed = 0.0045;
        amp = 0.045;
        freq = 3.2;
        pulse = 1.0 + Math.sin(m.time * 2.0) * 0.025;
      } else {
        speed = 0.008;
        const envelope = (Math.sin(m.time * 3.8) * 0.5 + 0.5) * (Math.cos(m.time * 2.3) * 0.4 + 0.6);
        amp = 0.035 + envelope * 0.095;
        freq = 5.0;
        pulse = 1.01 + envelope * 0.055;
      }

      if (!m.dragging) {
        m.velY += (speed - m.velY) * 0.05;
        m.rotY += m.velY;
        m.rotX += (0.22 - m.rotX) * 0.02;
      }
      const cosY = Math.cos(m.rotY);
      const sinY = Math.sin(m.rotY);
      const cosX = Math.cos(m.rotX);
      const sinX = Math.sin(m.rotX);

      const points = dots.map((p) => {
        const r = pulse + Math.sin(p.phi * freq - m.time * 2.4 + p.theta * 2) * amp;
        const x1 = p.x * r * cosY - p.z * r * sinY;
        const z1 = p.z * r * cosY + p.x * r * sinY;
        const y2 = p.y * r * cosX - z1 * sinX;
        const z2 = z1 * cosX + p.y * r * sinX;
        const perspective = 3.2 / (3.2 - z2);
        return { x: cx + x1 * base * perspective, y: cy + y2 * base * perspective, z: z2 };
      });
      points.sort((a, b) => a.z - b.z);

      const disc = (x: number, y: number, radius: number, fill: string) => {
        ctx.beginPath();
        ctx.arc(x, y, radius, 0, Math.PI * 2);
        ctx.fillStyle = fill;
        ctx.fill();
      };
      for (const pt of points) {
        const depth = Math.max(0, Math.min(1, (pt.z + 1) / 2));
        const radius = (1.5 + depth * 2.15) * (size / 360);
        let r: number;
        let g: number;
        let b: number;
        let alpha: number;
        if (muted) {
          if (dark) {
            [r, g, b, alpha] = [71 + depth * 75, 85 + depth * 80, 105 + depth * 85, 0.22 + depth * 0.55];
          } else {
            [r, g, b, alpha] = [148 - depth * 45, 163 - depth * 35, 184 - depth * 35, 0.22 + depth * 0.55];
          }
        } else if (dark) {
          const boost = Math.pow(depth, 1.35);
          [r, g, b, alpha] = [6 + boost * 104, 95 + boost * 136, 70 + boost * 113, 0.24 + Math.pow(depth, 1.1) * 0.74];
          if (depth > 0.55) {
            const glow = (depth - 0.55) / 0.45;
            const speaking = state === 'speaking';
            disc(pt.x, pt.y, radius * (speaking ? 2.6 : 2.1), `rgba(52, 211, 153, ${(glow * (speaking ? 0.26 : 0.16)).toFixed(3)})`);
          }
        } else {
          [r, g, b, alpha] = [118 - depth * 102, 196 - depth * 58, 166 - depth * 68, 0.22 + Math.pow(depth, 1.15) * 0.75];
          if (state === 'speaking' && depth > 0.78) disc(pt.x, pt.y, radius * 2.1, `rgba(16, 185, 129, ${(depth - 0.78) * 0.35})`);
        }
        disc(pt.x, pt.y, radius, `rgba(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)}, ${alpha.toFixed(3)})`);
      }
      frame = requestAnimationFrame(draw);
    };
    draw();
    return () => cancelAnimationFrame(frame);
  }, [size]);

  return (
    <canvas
      ref={canvas}
      aria-label="Interactive 3D voice sphere: drag to rotate"
      style={{ width: size, height: size }}
      className="vs-canvas"
      onPointerDown={(e) => {
        const m = motion.current;
        [m.dragging, m.x, m.y] = [true, e.clientX, e.clientY];
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const m = motion.current;
        if (!m.dragging) return;
        // The canvas may be drawn scaled; the turn follows the pointer on screen all the same.
        m.velY = (e.clientX - m.x) * 0.006;
        m.rotY += m.velY;
        m.rotX = Math.max(-0.65, Math.min(0.85, m.rotX + (e.clientY - m.y) * 0.006));
        [m.x, m.y] = [e.clientX, e.clientY];
      }}
      onPointerUp={(e) => {
        motion.current.dragging = false;
        e.currentTarget.releasePointerCapture(e.pointerId);
      }}
      onPointerCancel={() => (motion.current.dragging = false)}
    />
  );
}
