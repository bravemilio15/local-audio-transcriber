<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { api, type View } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { clock, duration, people } from '../lib/text';
  import Drop, { type Mood, type Motion } from './Drop.svelte';

  /** Tiempo que se ve el resultado antes de volver a reposo. */
  const SHOWN = 12_000;

  let look = $state({ hover: false, held: false, hidden: false, stuck: false });
  let opening = $state(false);
  let over = $state(false);
  let panel = $state(false);
  let ball: Drop;
  let place: HTMLElement;
  const motion: Motion = { x: 0, y: 0, wall: null };

  const a = $derived(app.active);
  const mood = $derived.by((): Mood => {
    if (over) return 'drop';
    if (a) {
      if (a.paused) return 'paused';
      if (!a.live || app.screen === 'processing') return 'working';
      return app.notices.includes('silent') ? 'silent' : 'live';
    }
    if (opening) return 'opening';
    if (app.screen === 'processing') return 'working';
    if (app.error) return 'error';
    if (app.saved) return 'saved';
    if (look.held) return 'held';
    return look.hover || panel ? 'awake' : 'rest';
  });
  const time = $derived(a?.live && app.screen !== 'processing' ? (a.paused ? `En pausa, ${clock(app.elapsed)}` : clock(app.elapsed)) : null);
  const NAMES: Record<Mood, string> = {
    rest: 'Grabar con Transcriptor local', awake: 'Grabar con Transcriptor local', held: 'Grabar con Transcriptor local', drop: 'Suelta el audio',
    opening: 'Preparando', live: 'Grabando', silent: 'No se oye nada', paused: 'En pausa', working: 'Procesando', saved: 'Guardado', error: 'Algo no salió bien',
  };

  $effect(() => {
    const listening = Promise.all([
      listen<typeof look>('look', (e) => (look = e.payload)),
      listen<Motion>('motion', (e) => {
        Object.assign(motion, e.payload);
        // Pegada a la pared se aclara; vuelve su color cuando el cursor se acerca.
        place.style.setProperty('--near', String(motion.wall?.near ?? 0));
        ball.wake();
      }),
      listen('opening', () => (opening = true)),
      listen<boolean>('panel', (e) => {
        panel = e.payload;
        // Ya se vio el resultado.
        if (!panel) app.forget();
      }),
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        over = payload.type === 'enter' || payload.type === 'over';
        if (payload.type === 'drop') void app.addFiles(payload.paths);
      }),
    ]);
    void app.start().then(() => api.ballReady());
    return () => void listening.then((all) => all.forEach((stop) => stop()));
  });
  $effect(() => {
    if (a || app.saved || app.error) opening = false;
  });
  $effect(() => {
    void api.ballIdle(['rest', 'awake', 'held'].includes(mood));
  });
  $effect(() => {
    if ((mood !== 'saved' && mood !== 'error') || panel) return;
    const timer = setTimeout(() => app.forget(), SHOWN);
    return () => clearTimeout(timer);
  });

  let from: { x: number; y: number; grip: [number, number]; moved: boolean } | null = null;
  /** Últimos pasos de la mano: al soltarla dicen si la lanzó. */
  let steps: { t: number; x: number }[] = [];
  function thrown(now: number) {
    const last = steps.filter((s) => now - s.t < 130);
    const time = last.length > 1 ? last.at(-1)!.t - last[0]!.t : 0;
    // Si la mano se detuvo antes de soltarla, no la lanzó.
    return time > 0 && now - last.at(-1)!.t < 80 ? ((last.at(-1)!.x - last[0]!.x) / time) * 1000 : 0;
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    steps = [{ t: e.timeStamp, x: e.screenX }];
    from = { x: e.screenX, y: e.screenY, grip: [e.offsetX - 32, e.offsetY - 32], moved: false };
  }
  function move(e: PointerEvent) {
    if (from) steps = [...steps.slice(-40), { t: e.timeStamp, x: e.screenX }];
    if (!from || from.moved || Math.hypot(e.screenX - from.x, e.screenY - from.y) < 4) return;
    from.moved = true;
    void api.ballGrab(...from.grip);
  }
  function up(e: PointerEvent) {
    const was = from;
    from = null;
    if (was?.moved) void api.ballDrop(thrown(e.timeStamp));
    else if (was && e.type === 'pointerup') void click();
  }
  function menu(e: MouseEvent) {
    e.preventDefault();
    from = null;
    void api.ballClick({ mode: 'menu', session: a?.session ?? null, detail: '' });
  }
  async function click() {
    // Pegada a la pared, el primer clic solo la despega.
    if (look.stuck) return void api.ballFree();
    if (mood === 'opening') return;
    // Falta el modelo, la clave o leer el recordatorio: eso se hace en la ventana.
    if (!app.boot?.models.usable) app.boot = await api.boot();
    if (app.boot.locked || !app.boot.models.usable || !app.settings.consent) return void api.showMain();
    const s = app.saved;
    const view: View = a
      ? { mode: 'session', session: a.session, detail: '' }
      : app.error
        ? { mode: 'error', session: null, detail: app.error.message }
        : s
          ? { mode: 'saved', session: s.session, detail: duration(s.durationMs) + (s.people ? `, ${people(s.people)}` : '') }
          : { mode: 'choose', session: null, detail: '' };
    if (mood === 'working' && !a) return;
    await api.ballClick(view);
  }
</script>

<div bind:this={place} class={['place', mood === 'rest' && (look.stuck ? 'stuck' : look.hidden ? 'hidden' : 'quiet')]}>
  <Drop bind:this={ball} size={56} {mood} {motion} muted={!!a?.mic && a.muted && a.live} />
  <button type="button" class={{ 'held': look.held }} aria-label={NAMES[mood]} tabindex="-1" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} oncontextmenu={menu}></button>
  {#if time && !panel && !look.stuck}<span class="time num">{time}</span>{/if}
</div>

<style>
  /* El centro coincide con CENTER en ball.rs. */
  .place { position: absolute; left: 54px; top: 34px; width: 56px; transition: opacity .3s; animation: born .7s var(--ease) both; }
  @keyframes born { from { opacity: 0; transform: scale(.2); } }
  .quiet { opacity: .85; }
  .hidden { opacity: .65; }
  .stuck { opacity: calc(.5 + .5 * var(--near, 0)); transition: none; }
  @media (prefers-reduced-motion: reduce) { .place { animation: fade .2s both; } }
  button, button:hover:not(:disabled), button:active:not(:disabled) { position: absolute; left: -4px; top: -4px; width: 64px; height: 64px; padding: 0; border-radius: 50%; background: transparent; transform: none; cursor: grab; touch-action: none; }
  .held { cursor: grabbing !important; }
  .time { position: absolute; left: 50%; top: 68px; transform: translateX(-50%); padding: 1px 9px; border-radius: 10px; background: var(--c); color: var(--t); font-size: 13px; white-space: nowrap; box-shadow: 0 1px 5px rgba(0, 0, 0, .3); pointer-events: none; }
</style>
