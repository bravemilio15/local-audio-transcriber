<script lang="ts">
  import { app } from '../lib/app.svelte';
  import type { Segment } from '../lib/api';
  import { who, type Who } from '../lib/text';

  /** La línea de tiempo: quién habla en cada momento. Lo ya oído va en color pleno. */
  let { segments, total, position, color }: { segments: Segment[]; total: number; position: number; color: (w: Who) => string } = $props();
  let width = $state(0);
  let ahead = $state<HTMLCanvasElement>();
  let heard = $state<HTMLCanvasElement>();

  /** Frases seguidas de la misma persona, en una sola pieza. */
  const turns = $derived.by(() => {
    const out: { who: Who; from: number; to: number }[] = [];
    for (const s of segments) {
      if (s.sound) continue;
      const last = out.at(-1);
      if (last && last.who === who(s) && s.start_ms - last.to < 2500) last.to = Math.max(last.to, s.end_ms);
      else out.push({ who: who(s), from: s.start_ms, to: s.end_ms });
    }
    return out;
  });

  $effect(() => {
    void app.dark;
    if (!ahead || !heard || !width || !total) return;
    const ratio = devicePixelRatio;
    const style = getComputedStyle(document.documentElement);
    const paint = (w: Who) => style.getPropertyValue(w === null ? '--ac' : color(w).slice(4, -1)) || '#888';
    for (const canvas of [ahead, heard]) {
      canvas.width = width * ratio;
      canvas.height = 16 * ratio;
      const x = canvas.getContext('2d')!;
      for (const t of turns) {
        const [a, b] = [(t.from / total) * canvas.width, (t.to / total) * canvas.width];
        const w = Math.max(ratio, b - a - 2 * ratio);
        x.fillStyle = paint(t.who);
        x.beginPath();
        x.roundRect(a, 0, w, canvas.height, Math.min(5 * ratio, w / 2));
        x.fill();
      }
    }
  });
</script>

<div class="voices" bind:clientWidth={width} aria-hidden="true">
  <canvas class="ahead" bind:this={ahead}></canvas>
  <canvas bind:this={heard} style:clip-path="inset(0 {100 - (position / total) * 100}% 0 0)"></canvas>
  <i style:left="{(position / total) * 100}%"></i>
</div>

<style>
  .voices { position: absolute; inset: 0; pointer-events: none; }
  canvas { position: absolute; top: 6px; left: 0; width: 100%; height: 16px; }
  .ahead { opacity: .34; }
  i { position: absolute; top: 0; width: 4px; height: 28px; margin-left: -2px; border-radius: 2px; background: var(--t); }
</style>
