<script lang="ts">
  import { app } from '../lib/app.svelte';

  type Mood = 'ready' | 'live' | 'paused' | 'working' | 'loading' | 'warning' | 'error';
  let { size, mood = 'ready', fill = 1, label }: { size: number; mood?: Mood; fill?: number; label?: string } = $props();
  let canvas: HTMLCanvasElement;

  const TAU = Math.PI * 2;
  // Giro, deformación y cuánto sigue al volumen.
  const motion: Record<Mood, [number, number, number]> = {
    ready: [0.3, 0.012, 0],
    live: [0.7, 0.02, 1],
    paused: [0.04, 0.004, 0],
    working: [1.9, 0.022, 0],
    loading: [0.6, 0.01, 0],
    warning: [0.3, 0.012, 1],
    error: [0.04, 0.004, 0],
  };
  const palettes = {
    blue: { light: ['#2F5F8A', '#6C9AC2', '#B9D2E6', '#FCFAF5'], dark: ['#5E88AE', '#8FB8DB', '#C9DDED', '#ECE8DF'] },
    gray: { light: ['#77736A', '#A19C91', '#CBC6BA', '#F1EDE4'], dark: ['#6F6B63', '#8E8A80', '#BDB8AD', '#DAD5CA'] },
    amber: { light: ['#7D5716', '#C2954A', '#E8D0A0', '#FFFBF0'], dark: ['#A37C36', '#D3A95F', '#EBD3A3', '#F6EEDC'] },
    red: { light: ['#9C3B34', '#CB7A71', '#EBC0B9', '#FFF8F4'], dark: ['#B0605A', '#DB8D83', '#F0C2BB', '#F7E9E4'] },
  };
  const colors = $derived(palettes[mood === 'paused' ? 'gray' : mood === 'warning' ? 'amber' : mood === 'error' ? 'red' : 'blue'][app.dark ? 'dark' : 'light']);

  let phase = 2;
  let volume = 0;
  let now: [number, number, number] = [0.3, 0.012, 0];

  function draw() {
    const x = canvas.getContext('2d')!;
    const z = canvas.width;
    const o = z / 2;
    const R = o * (0.8 + volume * 0.1);
    x.clearRect(0, 0, z, z);
    x.save();
    x.beginPath();
    for (let i = 0; i <= 80; i++) {
      const a = (i / 80) * TAU;
      const r = R * (1 + (now[1] + volume * 0.03) * (Math.sin(a * 3 + phase * 1.3) + Math.sin(a * 2 - phase * 1.7) * 0.8));
      x.lineTo(o + Math.cos(a) * r, o + Math.sin(a) * r);
    }
    x.clip();
    x.fillStyle = colors[1]!;
    x.fillRect(0, 0, z, z);
    const spots = [[0, 0.9, 1, 0.55, 1.15], [2, 1.3, -0.8, 0.6, 1], [3, 0.7, 1.2, 0.4, 0.6], [0, 1.1, -1.1, 0.65, 0.8], [2, 0.5, 0.6, 0.45, 0.7]] as const;
    spots.forEach(([k, fx, fy, d, q], i) => {
      const X = o + Math.cos(phase * fx + i * 1.9) * R * d;
      const Y = o + Math.sin(phase * fy + i * 2.4) * R * d;
      const g = x.createRadialGradient(X, Y, 0, X, Y, R * q);
      g.addColorStop(0, colors[k]!);
      g.addColorStop(1, `${colors[k]}00`);
      x.fillStyle = g;
      x.fillRect(0, 0, z, z);
    });
    if (fill < 1) {
      // Lo que falta se ve más claro, con el borde como agua.
      x.globalCompositeOperation = 'destination-out';
      x.globalAlpha = 0.72;
      const y = o + R - 2 * R * fill;
      x.beginPath();
      x.moveTo(0, 0);
      for (let i = 0; i <= 20; i++) x.lineTo((i * z) / 20, y + z * 0.02 * Math.sin(i * 0.6 + phase * 3));
      x.lineTo(z, 0);
      x.fill();
    }
    x.restore();
  }

  $effect(() => {
    void [colors, fill, mood];
    draw();
  });

  $effect(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    let last = 0;
    let frame = 0;
    let timer = 0;
    // Con pausas en vez de despertar en cada cuadro: 30 por segundo como máximo, menos si nada
    // cambia, y casi ninguno si la persona está en otra ventana.
    const again = () => {
      const quiet = mood !== 'live' && mood !== 'working' && mood !== 'loading';
      const wait = !document.hasFocus() ? (quiet ? 1000 : 100) : quiet ? 100 : 26;
      timer = window.setTimeout(() => (frame = requestAnimationFrame(tick)), wait);
    };
    function tick(t: number) {
      again();
      if (document.hidden) return;
      const dt = Math.min(0.12, (t - last) / 1000);
      last = t;
      const target = motion[mood];
      const ease = 1 - Math.exp(-dt * 5);
      now = [now[0] + (target[0] - now[0]) * ease, now[1] + (target[1] - now[1]) * ease, now[2] + (target[2] - now[2]) * ease];
      // El oído percibe el volumen de forma no lineal: la raíz lo hace visible en voz baja.
      const heard = Math.sqrt(Math.max(app.level.main, app.level.mic)) * now[2];
      volume += (heard - volume) * (1 - Math.exp(-dt * 9));
      phase += dt * (now[0] + volume * 0.8);
      draw();
    }
    again();
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
  });
</script>

<canvas bind:this={canvas} class="grow-in" width={size * 2} height={size * 2} style:width="{size}px" style:height="{size}px" role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : 'true'}></canvas>

<style>
  canvas { flex: none; }
</style>
