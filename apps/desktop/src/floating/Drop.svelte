<script lang="ts" module>
  export type Mood = 'rest' | 'awake' | 'held' | 'drop' | 'opening' | 'live' | 'silent' | 'paused' | 'working' | 'saved' | 'error';
</script>

<script lang="ts">
  import { app } from '../lib/app.svelte';

  /** `speed` es la velocidad en píxeles por segundo; se lee en cada cuadro, sin volver a dibujar el resto. */
  let { size, mood, speed, muted = false }: { size: number; mood: Mood; speed: { x: number; y: number }; muted?: boolean } = $props();
  let canvas: HTMLCanvasElement;

  const TAU = Math.PI * 2;
  type Color = [number, number, number];
  const palettes = {
    blue: { light: ['#2F5F8A', '#6C9AC2', '#B9D2E6', '#FCFAF5'], dark: ['#5E88AE', '#8FB8DB', '#C9DDED', '#ECE8DF'] },
    gray: { light: ['#77736A', '#A19C91', '#CBC6BA', '#F1EDE4'], dark: ['#6F6B63', '#8E8A80', '#BDB8AD', '#DAD5CA'] },
    green: { light: ['#3B6B4B', '#6FA07F', '#B6D3BE', '#F4FAF2'], dark: ['#5E8D6C', '#9AC7A6', '#CBE3D1', '#EDF4EA'] },
    red: { light: ['#9C3B34', '#CB7A71', '#EBC0B9', '#FFF8F4'], dark: ['#B0605A', '#DB8D83', '#F0C2BB', '#F7E9E4'] },
  };
  // Color, giro, deformación, cuánto sigue al volumen y tamaño.
  const looks: Record<Mood, [keyof typeof palettes, number, number, number, number]> = {
    rest: ['blue', 0, 0.004, 0, 0.9],
    awake: ['blue', 0.9, 0.014, 0, 1],
    held: ['blue', 1.2, 0.016, 0, 1.04],
    drop: ['blue', 1.2, 0.02, 0, 1.1],
    opening: ['blue', 0.7, 0.01, 0, 0.94],
    live: ['blue', 0.8, 0.02, 1, 0.94],
    silent: ['gray', 0.05, 0.004, 0, 0.9],
    paused: ['gray', 0, 0.004, 0, 0.9],
    working: ['blue', 2.4, 0.024, 0, 0.88],
    saved: ['green', 0.2, 0.004, 0, 1],
    error: ['red', 0, 0.004, 0, 1],
  };
  const SYMBOLS: Partial<Record<Mood, string>> = { paused: 'M9 7v10M15 7v10', error: 'M8 8l8 8M16 8l-8 8', drop: 'M12 5v10M7.5 11l4.5 4.5 4.5-4.5M6 19h12' };
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as Color;
  const css = (c: Color, a: number) => `rgba(${c.map(Math.round).join(',')},${a})`;
  const colorsOf = (m: Mood) => palettes[looks[m][0]][app.dark ? 'dark' : 'light'].map(rgb);

  let now = [0, 0.004, 0, 0.9];
  let colors = colorsOf('rest');
  let phase = 2;
  let volume = 0;
  let vx = 0;
  let vy = 0;
  let fill = 1;
  let arc = 0;

  function move(dt: number) {
    const k = 1 - Math.exp(-dt * 7);
    const goal = looks[mood].slice(1) as number[];
    now = now.map((v, i) => v + (goal[i]! - v) * k);
    const next = colorsOf(mood);
    colors = colors.map((c, i) => c.map((v, j) => v + (next[i]![j]! - v) * k) as Color);
    // El oído percibe el volumen de forma no lineal: la raíz lo hace visible en voz baja.
    const heard = Math.min(1, Math.sqrt(Math.max(app.level.main, app.level.mic)) * 1.4) * now[2]!;
    volume += (heard - volume) * (1 - Math.exp(-dt * 12));
    const follow = 1 - Math.exp(-dt * 12);
    vx += (speed.x - vx) * follow;
    vy += (speed.y - vy) * follow;
    phase += dt * (now[0]! + volume * 1.1 + Math.min(2, Math.hypot(vx, vy) / 300));
    arc += dt * 3.4;
    fill = mood === 'opening' ? Math.min(0.94, fill + dt * (1 - fill) * 1.6) : fill + (1 - fill) * k;
    // Nada se mueve ya: se deja de dibujar hasta el próximo cambio.
    const still = goal.every((v, i) => Math.abs(v - now[i]!) < 0.002) && now[0]! < 0.002 && fill > 0.998 && Math.hypot(vx, vy) < 2;
    return !still;
  }

  function draw() {
    const x = canvas.getContext('2d')!;
    const L = size * 2;
    const W = canvas.width;
    const o = W / 2;
    const R = (L / 2) * (now[3]! + volume * 0.09) * 0.94;
    const accent = colors[1]!;
    x.clearRect(0, 0, W, W);
    const tail = Math.min(0.62, Math.hypot(vx, vy) / (size * 26));
    const back = Math.atan2(-vy, -vx);
    const ring = (radius: number, alpha: number, width: number, from = 0, to = TAU) => {
      x.beginPath();
      x.arc(o, o, radius, from, to);
      x.strokeStyle = css(accent, alpha);
      x.lineWidth = L * width;
      x.lineCap = 'round';
      x.stroke();
    };
    if (now[2]! > 0.05) {
      ring(R * (1.12 + volume * 0.16), 0.5 * now[2]! * (0.35 + volume), 0.025);
      ring(R * (1.2 + volume * 0.42), 0.26 * now[2]! * (0.35 + volume), 0.025);
    }
    if (mood === 'working') ring(R * 1.27, 1, 0.0375, arc, arc + 1.5 + Math.sin(arc * 0.7) * 0.7);
    if (mood === 'drop') {
      x.setLineDash([L * 0.085, L * 0.065]);
      ring(R * 1.26, 0.95, 0.03, arc * 0.16, arc * 0.16 + TAU);
      x.setLineDash([]);
    }
    const shape = new Path2D();
    for (let i = 0; i <= 96; i++) {
      const a = (i / 96) * TAU;
      const d = Math.cos(a - back);
      let r = R * (1 + (now[1]! + volume * 0.035) * (Math.sin(a * 3 + phase * 1.3) + Math.sin(a * 2 - phase * 1.7) * 0.8));
      // Agarrada, se estira como una gota hacia donde viene.
      r *= d > 0 ? 1 + tail * d * d * d : 1 + tail * 0.1 * d;
      r *= 1 - tail * 0.16 * (1 - d * d);
      shape.lineTo(o + Math.cos(a) * r, o + Math.sin(a) * r);
    }
    shape.closePath();
    x.save();
    x.shadowColor = app.dark ? 'rgba(0,0,0,.5)' : 'rgba(43,42,39,.32)';
    x.shadowBlur = L * (0.11 + tail * 0.12);
    x.shadowOffsetY = L * (0.04 + tail * 0.05);
    x.fillStyle = css(accent, 1);
    x.fill(shape);
    x.restore();
    x.save();
    x.clip(shape);
    const spots = [[0, 0.9, 1, 0.55, 1.15], [2, 1.3, -0.8, 0.6, 1], [3, 0.7, 1.2, 0.4, 0.6], [0, 1.1, -1.1, 0.65, 0.8], [2, 0.5, 0.6, 0.45, 0.7]] as const;
    spots.forEach(([n, fx, fy, d, q], i) => {
      const X = o + Math.cos(phase * fx + i * 1.9) * R * d;
      const Y = o + Math.sin(phase * fy + i * 2.4) * R * d;
      const g = x.createRadialGradient(X, Y, 0, X, Y, R * q);
      g.addColorStop(0, css(colors[n]!, 1));
      g.addColorStop(1, css(colors[n]!, 0));
      x.fillStyle = g;
      x.fillRect(0, 0, W, W);
    });
    if (fill < 0.995) {
      const y = o + R - 2 * R * fill;
      x.beginPath();
      x.moveTo(0, 0);
      for (let i = 0; i <= 24; i++) x.lineTo((i * W) / 24, y + L * 0.025 * Math.sin(i * 0.9 + phase * 5));
      x.lineTo(W, 0);
      x.fillStyle = app.dark ? 'rgba(38,37,36,.74)' : 'rgba(252,250,245,.78)';
      x.fill();
    }
    if (mood === 'saved' || mood in SYMBOLS) {
      // Los símbolos se leen sobre un velo oscuro.
      x.fillStyle = app.dark ? 'rgba(38,37,36,.5)' : css(colors[0]!, 0.62);
      x.fillRect(0, 0, W, W);
    }
    x.restore();
    x.strokeStyle = app.dark ? 'rgba(236,232,223,.42)' : 'rgba(252,250,245,.9)';
    x.lineWidth = L * 0.015;
    x.stroke(shape);
  }

  let frame = 0;
  let last = 0;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  function tick(t: number) {
    frame = 0;
    if (t - last < 15) return void wake();
    const dt = calm.matches ? 10 : Math.min(0.05, (t - last) / 1000);
    last = t;
    const alive = move(dt);
    draw();
    if (alive && !calm.matches) wake();
  }
  /** Vuelve a dibujar si estaba quieta. */
  export function wake() {
    if (!frame) frame = requestAnimationFrame(tick);
  }

  $effect(() => {
    void [app.dark, calm.matches && app.level];
    if (mood === 'opening') fill = 0;
    wake();
  });
  $effect(() => () => cancelAnimationFrame(frame));
</script>

<div class="ball" style:width="{size}px" style:height="{size}px">
  <canvas bind:this={canvas} width={size * 4.4} height={size * 4.4} aria-hidden="true"></canvas>
  {#if mood === 'saved'}
    <svg class="symbol" viewBox="0 0 24 24" aria-hidden="true"><path class="check" pathLength="1" d="M6.5 12.5l3.8 3.8 7.4-8.2" /></svg>
  {:else if SYMBOLS[mood]}
    <svg class="symbol" viewBox="0 0 24 24" aria-hidden="true"><path d={SYMBOLS[mood]} /></svg>
  {/if}
  {#if mood === 'live'}<span class="dot"></span>{/if}
  {#if mood === 'silent'}<span class="badge warn"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5ZM16 9.5l5 5M21 9.5l-5 5" /></svg></span>{/if}
  {#if muted}<span class="badge mic"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.5a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0v-5a3 3 0 0 1 3-3ZM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M4 4l16 16" /></svg></span>{/if}
</div>

<style>
  .ball { position: relative; }
  canvas { position: absolute; inset: -60%; width: 220%; height: 220%; pointer-events: none; }
  svg { display: block; fill: none; stroke: currentColor; stroke-width: 3; stroke-linecap: round; stroke-linejoin: round; }
  .symbol { position: absolute; inset: 24%; width: 52%; height: 52%; color: #FCFAF5; }
  .check { stroke-dasharray: 1; animation: check .42s .2s ease-out backwards; }
  @keyframes check { from { stroke-dashoffset: 1; } }
  .dot, .badge { position: absolute; bottom: 0; border-radius: 50%; box-shadow: 0 0 0 2px var(--c); }
  .dot { right: 0; width: 25%; height: 25%; background: #B23A32; }
  :global([data-theme=dark]) .dot { background: #F0786C; }
  .badge { width: 36%; height: 36%; display: grid; place-items: center; }
  .badge svg { width: 70%; height: 70%; stroke-width: 2.6; }
  .warn { right: -4%; background: var(--av); color: var(--on); }
  .mic { left: -4%; background: var(--t); color: var(--c); }
  @media (prefers-reduced-motion: reduce) { .check { animation: none; } }
</style>
