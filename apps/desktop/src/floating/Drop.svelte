<script lang="ts" module>
  export type Mood = 'rest' | 'awake' | 'held' | 'drop' | 'opening' | 'live' | 'silent' | 'paused' | 'working' | 'saved' | 'error';

  /** La pared de la pantalla. `d`: a qué distancia del centro está; `near`: cuánto se acercó el cursor. */
  export interface Wall {
    d: number;
    near: number;
    stuck: boolean;
    side: number;
  }
  /** Lo que cambia en cada cuadro. Se lee al dibujar, sin volver a calcular el resto. */
  export interface Motion {
    x: number;
    y: number;
    wall: Wall | null;
  }

  const TAU = Math.PI * 2;
  type Color = [number, number, number];
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as Color;
  // De lo profundo a la luz. El azul cambia con el tema; los de aviso son iguales en los dos.
  const palettes = {
    blue: ['#2F5F8A', '#6C9AC2', '#B9D2E6', '#F4F8FB'].map(rgb),
    night: ['#4F7DA6', '#8FB8DB', '#C9DDED', '#EEF4F8'].map(rgb),
    gray: ['#5F5C55', '#8B877D', '#B4AFA3', '#D8D3C8'].map(rgb),
    green: ['#2C6A43', '#4C9467', '#8CC9A2', '#D3F0DC'].map(rgb),
    orange: ['#A65312', '#DB7F28', '#F5B566', '#FFE6BF'].map(rgb),
    red: ['#912B26', '#C6504A', '#EC918A', '#FFD3CE'].map(rgb),
  };
  interface Look {
    color: keyof typeof palettes;
    /** Giro, deformación, cuánto sigue al volumen y tamaño. */
    form: [number, number, number, number];
    /** Quieta muestra las ondas; en movimiento, la bolita sola. */
    waves?: boolean;
    symbol?: string;
  }
  const looks: Record<Mood, Look> = {
    rest: { color: 'blue', form: [0, 0.004, 0, 0.9], waves: true },
    awake: { color: 'blue', form: [0.9, 0.014, 0, 1], waves: true },
    held: { color: 'blue', form: [1.2, 0.016, 0, 1.04] },
    drop: { color: 'blue', form: [1.5, 0.02, 0, 1.1], symbol: 'M12 5.5v9M8 11l4 4 4-4M7 18.5h10' },
    opening: { color: 'blue', form: [0.9, 0.01, 0, 0.94] },
    live: { color: 'blue', form: [0.9, 0.02, 1, 0.94], waves: true },
    silent: { color: 'orange', form: [0.7, 0.012, 0, 0.96], symbol: 'M5.5 9.8v4.4h2.8l3.9 3.3V6.5L8.3 9.8ZM15.6 10l3.9 4M19.5 10l-3.9 4' },
    paused: { color: 'gray', form: [0.12, 0.006, 0, 0.92], waves: true },
    working: { color: 'blue', form: [3, 0.024, 0, 0.92], waves: true },
    saved: { color: 'green', form: [0.6, 0.008, 0, 1], symbol: 'M7 12.4l3.5 3.5 6.8-7.5' },
    error: { color: 'red', form: [0.7, 0.01, 0, 1], symbol: 'M8.4 8.4l7.2 7.2M15.6 8.4l-7.2 7.2' },
  };
  const MUTED = 'M12 4.5a2.6 2.6 0 0 1 2.6 2.6v4.4a2.6 2.6 0 0 1-5.2 0V7.1a2.6 2.6 0 0 1 2.6-2.6ZM6.5 11.5a5.5 5.5 0 0 0 11 0M12 17v2.5M5 5l14 14';
  /** Las cuatro barras del icono: lugar y media altura, para un radio de 30. */
  const BARS = [[-12, 3.5], [-4, 10], [4, 6.5], [12, 3]] as const;
  /** Cada cuánto las ondas se deshacen y vuelven a brotar. */
  const CYCLE = 18;
  /** En reposo casi nada cambia: basta con pocos cuadros por segundo. */
  const SLOW = 90;
  const GENTLE = 26;

  const clamp = (v: number) => Math.max(0, Math.min(1, v));
  const soft = (v: number) => v * v * (3 - 2 * v);
  const mix = (a: Color, b: Color, k: number) => a.map((v, i) => v + (b[i]! - v) * k) as Color;
  const css = (c: Color, a: number) => `rgba(${c.map(Math.round).join(',')},${a})`;
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../lib/app.svelte';

  /** `demo` inventa una voz, para mostrarla fuera de una grabación. */
  let { size, mood, motion, muted = false, demo = false }: { size: number; mood: Mood; motion?: Motion; muted?: boolean; demo?: boolean } = $props();
  let canvas: HTMLCanvasElement;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');

  const colorsOf = (m: Mood) => palettes[looks[m].color === 'blue' && app.dark ? 'night' : looks[m].color];
  const first = untrack(() => mood);
  let form = [...looks[first].form];
  let last = first;
  let colors = untrack(() => colorsOf(first));
  let before = colors;
  /** El color nuevo sube como un líquido, de 0 a 1. */
  let level = 1;
  let symbol = looks[first].symbol;
  let mark = symbol ? 1 : 0;
  let waves = 0;
  let rising = true;
  let two = 0;
  let [phase, volume, vx, vy, arc, time] = [2, 0, 0, 0, 0, 0];
  let wall: Wall | null = null;
  // El golpe contra la pared, y el temblor al soltarse.
  let [hit, hitSpeed, loose, shake] = [0, 0, 9, 0];

  /** Avanza `dt` segundos. Devuelve en cuántos milisegundos hace falta otro cuadro, o `null` si está quieta. */
  function move(dt: number): number | null {
    const k = 1 - Math.exp(-dt * 7);
    const look = looks[mood];
    form = form.map((v, i) => v + (look.form[i]! - v) * k);
    if (mood !== last) {
      if (look.color !== looks[last].color || mood === 'opening') {
        before = colors;
        level = 0;
      }
      last = mood;
    }
    if (mood === 'opening') before = palettes.gray;
    colors = colorsOf(mood);
    // Mientras carga el modelo sube despacio y no llega a llenarse.
    level = mood === 'opening' ? level + (0.9 - level) * (1 - Math.exp(-dt * 0.8)) : Math.min(1, level + dt / 1.15);
    if (look.symbol) {
      symbol = look.symbol;
      if (level > 0.45) mark = Math.min(1, mark + dt / 0.4);
    } else mark = Math.max(0, mark - dt / 0.18);

    time += dt;
    // El oído percibe el volumen de forma no lineal: la raíz lo hace visible en voz baja.
    let heard = Math.min(1, Math.sqrt(Math.max(app.level.main, app.level.mic)) * 1.4);
    if (demo) heard = clamp(Math.sin(time * 0.9) * 2 + 1.3) * (0.35 + 0.65 * Math.abs(Math.sin(time * 5.1) * Math.sin(time * 2.3 + 1)));
    volume += (heard * form[2]! - volume) * (1 - Math.exp(-dt * 12));
    const follow = 1 - Math.exp(-dt * 10);
    vx += ((motion?.x ?? 0) - vx) * follow;
    vy += ((motion?.y ?? 0) - vy) * follow;
    const speed = Math.hypot(vx, vy);
    phase += dt * (form[0]! + volume * 1.4 + Math.min(2, speed / 300) + (level < 1 ? 0.8 : 0));
    arc += dt * 3.4;

    const resting = mood === 'rest' || mood === 'awake';
    const turn = time % CYCLE;
    const alone = !look.waves || speed > 60 || (resting && turn > CYCLE - 2.4 && turn < CYCLE - 0.9);
    const was = waves;
    waves = clamp(waves + (alone ? -dt / 0.75 : dt / 0.95));
    if (was !== waves) rising = waves > was;
    two += ((mood === 'paused' ? 1 : 0) - two) * (1 - Math.exp(-dt * 9));
    touch(dt);

    const settled = level >= 1 && speed < 2 && waves === (look.waves ? 1 : 0) && form.every((v, i) => Math.abs(v - look.form[i]!) < 0.003) && loose > 0.5 && Math.abs(hit) < 0.004 && Math.abs(hitSpeed) < 0.05;
    if (calm.matches) return settled ? null : 16;
    // Quieta en su lugar basta con la mitad de los cuadros: lo que se mueve es la luz y las ondas.
    if (!settled) return speed < 2 && loose > 0.5 && Math.abs(hitSpeed) < 0.05 && level >= 1 ? GENTLE : 0;
    if (mood !== 'rest') return GENTLE;
    if (wall?.stuck) return null; // pegada y sin nadie cerca, no se mueve nada
    return Math.min(SLOW, Math.max(0, CYCLE - 2.4 - turn) * 1000 + 1);
  }

  function touch(dt: number) {
    const next = motion?.wall ?? null;
    if (next?.stuck && !wall?.stuck && time > 0.5) hitSpeed = 7;
    if (wall?.stuck && next && !next.stuck) [loose, shake] = [0, 1];
    wall = next && { ...next };
    loose += dt;
    shake *= Math.exp(-dt * 3.2);
    if (calm.matches || dt > 0.1) [hit, hitSpeed, shake] = [0, 0, 0];
    hitSpeed += (-hit * 260 - hitSpeed * 15) * dt;
    hit += hitSpeed * dt;
  }

  /** Corrientes de luz que suben y se deshacen arriba. */
  function currents(x: CanvasRenderingContext2D, c: Color[], o: number, R: number, W: number) {
    x.fillStyle = css(c[1]!, 1);
    x.fillRect(0, 0, W, W);
    const flows = [[0, 0.95, 0.11, 0.62], [2, 0.8, 0.15, 0.5], [0, 0.8, 0.13, 0.7], [3, 0.55, 0.17, 0.42], [2, 0.7, 0.12, 0.6], [0, 0.6, 0.16, 0.66], [3, 0.42, 0.14, 0.3]] as const;
    flows.forEach(([n, q, r, d], i) => {
      const p = (phase * r + i * 0.147 + 0.2) % 1;
      const X = o + Math.sin(phase * 0.55 + i * 2.1 + p * 2.4) * R * d;
      const Y = o + R * (1.45 - 2.9 * p);
      const a = Math.sin(Math.PI * p);
      const g = x.createRadialGradient(X, Y, 0, X, Y, R * q);
      g.addColorStop(0, css(c[n]!, 0.95 * a));
      g.addColorStop(1, css(c[n]!, 0));
      x.fillStyle = g;
      x.fillRect(0, 0, W, W);
    });
  }

  /** Lo que queda bajo la superficie del líquido. */
  function liquid(o: number, R: number, W: number, full: number, high: number, f: number) {
    const p = new Path2D();
    const y = o + R * 1.18 - R * 2.36 * full;
    p.moveTo(0, W);
    for (let i = 0; i <= 32; i++) {
      const X = (i * W) / 32;
      p.lineTo(X, y + high * (Math.sin((X / R) * 2.1 + f * 2.6) + 0.55 * Math.sin((X / R) * 3.7 - f * 1.9)));
    }
    p.lineTo(W, W);
    p.closePath();
    return p;
  }

  /** Las ondas del icono, vivas. Brotan como burbujas desde abajo y crecen; al irse, suben y se deshacen. */
  function bars(x: CanvasRenderingContext2D, o: number, R: number, axis: number) {
    const voice = form[2]!;
    x.strokeStyle = '#FFFFFF';
    x.lineCap = 'round';
    BARS.forEach(([place, h], i) => {
      const p = soft(clamp(waves * 1.75 - (rising ? i : 3 - i) * 0.25));
      if (p <= 0) return;
      const born = soft(clamp(p / 0.55));
      const grown = soft(clamp((p - 0.4) / 0.6));
      const still = 0.8 + 0.3 * Math.sin(time * 1.7 + i * 1.25);
      const talk = 0.3 + volume * (1.15 + 0.5 * Math.sin(time * 11 + i * 2.1));
      const run = 0.55 + 0.6 * Math.max(0, Math.sin(time * 6 - i * 0.9));
      let high = Math.min(12, h * (last === 'working' ? run : still * (1 - voice) + talk * voice * (1.15 + (10 - h) * 0.05)));
      high += (8 - high) * two;
      const X = axis + ((place + ((i < 2 ? -5.2 : 5.2) - place) * two) / 30) * R;
      const Y = o + (rising ? 1 : -1) * (1 - born) * R * 0.62;
      const H = (high / 30) * R * grown;
      x.globalAlpha = clamp(born * 1.3);
      x.lineWidth = R * (0.153 + 0.03 * two) * (0.55 + 0.45 * born);
      x.beginPath();
      x.moveTo(X, Y - H);
      x.lineTo(X, Y + H + 0.01);
      x.stroke();
    });
    x.globalAlpha = 1;
  }

  function outline(o: number, R: number, L: number, tail: number, back: number) {
    const shape = new Path2D();
    const D = wall ? wall.d * 2 : 0;
    const side = wall?.side ?? 1;
    const stuck = !!wall?.stuck;
    const wave = form[1]! + volume * 0.035 + (shake > 0.02 ? shake * 0.05 * Math.cos(loose * 17) : 0);
    for (let i = 0; i <= 96; i++) {
      const a = (i / 96) * TAU;
      const d = Math.cos(a - back);
      let r = R * (1 + wave * (Math.sin(a * 3 + phase * 1.3) + Math.sin(a * 2 - phase * 1.7) * 0.8));
      // Al moverla se estira como una gota hacia donde viene.
      r *= d > 0 ? 1 + tail * d * d * d : 1 + tail * 0.1 * d;
      r *= 1 - tail * 0.16 * (1 - d * d);
      let px = Math.cos(a) * r;
      let py = Math.sin(a) * r;
      if (stuck) {
        const z = px * side;
        const pressed = clamp((R - D) / (R * 0.75));
        const close = clamp((z + R) / (D + R));
        const push = 1 + hit * 0.5;
        py *= (1 + pressed * (0.1 + 0.24 * close ** 3)) * push;
        px = side * Math.min((z * (1 - 0.18 * pressed)) / push, D);
      }
      shape.lineTo(o + px, o + py);
    }
    shape.closePath();
    if (stuck && D > R * 0.8) {
      // El cuello de la gota: se afina cuanto más la jalan.
      const k = clamp((D - R * 0.8) / (L * 1.92 - R * 0.8));
      const base = R * (0.98 - 0.5 * k);
      const middle = R * (0.72 * (1 - k) ** 1.15 + 0.05);
      const g = 1.12 - 0.5 * k;
      const [sx, sy, t] = [R * Math.cos(g), R * Math.sin(g), R * (0.5 + 0.25 * k)];
      const [qx, qy] = [Math.min(sx + Math.sin(g) * t, D), Math.max(middle, sy - Math.cos(g) * t)];
      const fx = Math.max(qx, D - R * (0.2 + 0.25 * k));
      const X = (z: number) => o + side * z;
      // Girada, no reflejada: con el trazo al revés, donde se cruza con la bolita quedaría un hueco.
      const Y = (z: number) => o + side * z;
      const c = new Path2D();
      c.moveTo(X(0), Y(-sy * 0.9));
      c.lineTo(X(sx), Y(-sy));
      c.bezierCurveTo(X(qx), Y(-qy), X(fx), Y(-middle), X(D), Y(-base));
      c.lineTo(X(D), Y(base));
      c.bezierCurveTo(X(fx), Y(middle), X(qx), Y(qy), X(sx), Y(sy));
      c.lineTo(X(0), Y(sy * 0.9));
      c.closePath();
      shape.addPath(c);
    }
    if (wall && !stuck && loose < 0.45) {
      // Lo que quedó en la pared se recoge.
      const k = 1 - loose / 0.45;
      const c = new Path2D();
      c.ellipse(o + side * D, o, R * 0.55 * k * k, R * 0.46 * k, 0, 0, TAU);
      shape.addPath(c);
    }
    return shape;
  }

  function draw() {
    const x = canvas.getContext('2d')!;
    const L = size;
    const W = canvas.width;
    const o = W / 2;
    const R = L * (form[3]! + volume * 0.09) * 0.94;
    const accent = colors[1]!;
    x.clearRect(0, 0, W, W);
    const ring = (radius: number, alpha: number, width: number, from = 0, to = TAU) => {
      x.beginPath();
      x.arc(o, o, radius, from, to);
      x.strokeStyle = css(accent, alpha);
      x.lineWidth = L * width;
      x.lineCap = 'round';
      x.stroke();
    };
    const voice = form[2]!;
    if (voice > 0.05) {
      ring(R * (1.12 + volume * 0.16), 0.5 * voice * (0.35 + volume), 0.05);
      ring(R * (1.2 + volume * 0.42), 0.26 * voice * (0.35 + volume), 0.05);
    }
    if (mood === 'drop') {
      x.setLineDash([L * 0.17, L * 0.13]);
      ring(R * 1.26, 0.95, 0.06, arc * 0.16, arc * 0.16 + TAU);
      x.setLineDash([]);
    }
    const tail = Math.min(0.62, Math.hypot(vx, vy) / (L * 26));
    const shape = outline(o, R, L, tail, Math.atan2(-vy, -vx));
    if (wall && wall.near > 0.01) {
      x.save();
      x.globalAlpha = 0.55 * wall.near;
      x.shadowColor = css(colors[2]!, 1);
      x.shadowBlur = L * 0.55;
      x.fillStyle = css(accent, 1);
      x.fill(shape);
      x.restore();
    }
    x.save();
    x.shadowColor = app.dark ? 'rgba(0,0,0,.42)' : 'rgba(43,42,39,.26)';
    x.shadowBlur = L * (0.2 + tail * 0.3);
    x.shadowOffsetY = L * (0.07 + tail * 0.1);
    x.fillStyle = css(level < 0.5 ? before[1]! : accent, 1);
    x.fill(shape);
    x.restore();

    x.save();
    x.clip(shape);
    if (level < 1) {
      const n = mood === 'opening' ? level : soft(level);
      const high = R * 0.085 * (1 - n * 0.4);
      currents(x, before, o, R, W);
      for (const [ahead, alpha, f] of [[0.07, 0.45, phase + 1.4], [0, 1, phase]] as const) {
        x.save();
        x.globalAlpha = alpha;
        x.clip(liquid(o, R, W, n + ahead, high, f));
        currents(x, colors, o, R, W);
        x.restore();
      }
    } else currents(x, colors, o, R, W);
    // Un poco de volumen en la orilla, sin trazo.
    const edge = mix(before[0]!, colors[0]!, level);
    const shade = x.createRadialGradient(o - R * 0.25, o - R * 0.35, R * 0.4, o, o, R * 1.12);
    shade.addColorStop(0, css(edge, 0));
    shade.addColorStop(1, css(edge, 0.42));
    x.fillStyle = shade;
    x.fillRect(0, 0, W, W);
    if (mark > 0) {
      // El símbolo se lee sobre un poco de sombra.
      const h = x.createRadialGradient(o, o, 0, o, o, R * 0.8);
      h.addColorStop(0, css(colors[0]!, 0.62 * mark));
      h.addColorStop(0.55, css(colors[0]!, 0.42 * mark));
      h.addColorStop(1, css(colors[0]!, 0));
      x.fillStyle = h;
      x.fillRect(0, 0, W, W);
    }
    x.restore();

    const sign = (path: string, cx: number, cy: number, wide: number, color: string, width: number, part = 1) => {
      x.save();
      x.translate(cx - wide / 2, cy - wide / 2);
      x.scale(wide / 24, wide / 24);
      x.strokeStyle = color;
      x.lineWidth = width;
      x.lineCap = x.lineJoin = 'round';
      if (part < 1) x.setLineDash([40 * part, 60]);
      x.stroke(new Path2D(path));
      x.restore();
    };
    if (waves > 0) {
      x.save();
      if (wall?.stuck) {
        const D = wall.d * 2;
        x.beginPath();
        x.rect(wall.side > 0 ? 0 : o - D, 0, wall.side > 0 ? o + D : W, W);
        x.clip();
        bars(x, o, R * (0.62 + 0.38 * clamp(D / R)), o - wall.side * R * 0.3 * clamp((R - D) / (R * 0.75)));
      } else bars(x, o, R, o);
      x.restore();
    }
    if (mark > 0 && symbol) sign(symbol, o, o, L * 1.12, `rgba(255,255,255,${Math.min(1, mark * 2)})`, 2.5, soft(mark));
    // El punto y el micrófono se recortan de la bolita: entre los dos se ve el escritorio.
    const badge = (cx: number, cy: number, r: number, color: string) => {
      x.save();
      x.globalCompositeOperation = 'destination-out';
      x.beginPath();
      x.arc(cx, cy, r + L * 0.07, 0, TAU);
      x.fill();
      x.restore();
      x.beginPath();
      x.arc(cx, cy, r, 0, TAU);
      x.fillStyle = color;
      x.fill();
    };
    // Pegada, la mitad de la bolita queda fuera: el punto va del lado que se ve.
    const right = wall?.stuck && wall.side > 0 ? -1 : 1;
    if (mood === 'live') badge(o + right * L * 0.68, o + L * 0.68, L * 0.23, '#E0453B');
    if (muted && !wall?.stuck) {
      badge(o - L * 0.66, o + L * 0.66, L * 0.33, app.dark ? '#ECE8DF' : '#2B2A27');
      sign(MUTED, o - L * 0.66, o + L * 0.66, L * 0.5, app.dark ? '#262524' : '#FCFAF5', 2.2);
    }
    if (mood === 'working') ring(R * 1.2, 0.9, 0.06, arc, arc + 1.5 + Math.sin(arc * 0.7) * 0.7);
  }

  let frame = 0;
  let timer = 0;
  let drawn = 0;
  function tick(t: number) {
    frame = 0;
    if (t - drawn < 15) return request();
    // Tras una espera larga no se salta: en reposo el tiempo real sí cuenta.
    const dt = calm.matches ? 10 : Math.min(0.1, (t - drawn) / 1000);
    drawn = t;
    const next = move(dt);
    draw();
    // Con una pausa, para no despertar en cada cuadro de una pantalla de 165 Hz.
    if (next === 0) timer = window.setTimeout(request, 8);
    else if (next !== null) timer = window.setTimeout(request, next);
  }
  function request() {
    clearTimeout(timer);
    frame ||= requestAnimationFrame(tick);
  }
  /** Vuelve a dibujar ya, si estaba quieta o iba despacio. */
  export function wake() {
    request();
  }

  $effect(() => {
    void [app.dark, mood, muted, calm.matches && app.level];
    request();
  });
  $effect(() => () => {
    cancelAnimationFrame(frame);
    clearTimeout(timer);
  });
</script>

<div style:width="{size}px" style:height="{size}px">
  <canvas bind:this={canvas} width={size * 5.6} height={size * 5.6} style:width="{size * 2.8}px" style:height="{size * 2.8}px" style:margin="{size * -0.9}px" aria-hidden="true"></canvas>
</div>

<style>
  div { flex: none; }
  canvas { display: block; pointer-events: none; }
</style>
