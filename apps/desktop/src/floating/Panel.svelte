<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { tick } from 'svelte';
  import { api, failure, type Active, type AppInfo, type View } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { iconOf } from '../lib/sources';
  import { clock } from '../lib/text';
  import Icon from '../parts/Icon.svelte';
  import NameField from '../parts/Name.svelte';
  import Logo from '../parts/Logo.svelte';
  import Switch from '../parts/Switch.svelte';

  /** Las que suenan van primero; el resto se elige desde la ventana. */
  const SHOWN = 5;
  const MIC = 'mic';

  let view = $state<View | null>(null);
  let open = $state(true);
  let apps = $state<AppInfo[] | null>(null);
  let hasMic = $state(false);
  let chosen = $state<string | null>(null);
  let starting = $state(false);
  let problem = $state<string | null>(null);
  let turn = $state(0);
  let box = $state<HTMLElement>();

  const a = $derived(app.active);
  const shown = $derived((apps ?? []).filter((x, i) => i < SHOWN || x.process === chosen));
  const selected = $derived(apps?.find((x) => x.process === chosen));

  function receive(next: View) {
    view = next;
    problem = null;
    starting = false;
    open = true;
    turn += 1;
  }
  $effect(() => {
    const listening = Promise.all([
      listen<View>('view', (e) => receive(e.payload)),
      listen<boolean>('panel', (e) => (open = e.payload)),
    ]);
    void app.start();
    void api.panelView().then((v) => view ?? receive(v));
    return () => void listening.then((all) => all.forEach((stop) => stop()));
  });
  $effect(() => {
    if (!box) return;
    const watch = new ResizeObserver(() => void api.panelHeight(box!.offsetHeight));
    watch.observe(box);
    // En Linux una ventana oculta no dibuja, y sin dibujar nadie avisa de la medida.
    void view;
    void apps;
    void tick().then(() => box && api.panelHeight(box.offsetHeight));
    return () => watch.disconnect();
  });
  // La lista solo se actualiza con el panel a la vista.
  $effect(() => {
    if (!open || view?.mode !== 'choose') return;
    let alive = true;
    const look = async () => {
      try {
        const s = await api.sources();
        if (!alive) return;
        apps = s.apps;
        hasMic = s.mics.length > 0;
        if (chosen !== MIC && !apps.some((x) => x.process === chosen)) chosen = apps.find((x) => x.playing)?.process ?? null;
      } catch {
        // Se vuelve a intentar en la siguiente vuelta.
      }
    };
    void look();
    const timer = setInterval(look, 1500);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  });
  // La sesión terminó con el panel abierto.
  $effect(() => {
    if (open && view?.mode === 'session' && (!a || app.screen === 'processing')) void api.panelClose();
  });

  const actions = $derived([
    { name: 'Abrir la ventana', note: '', icon: 'M13.5 5H19v5.5M19 5l-7.5 7.5M10 6H6.5A1.5 1.5 0 0 0 5 7.5v10A1.5 1.5 0 0 0 6.5 19h10a1.5 1.5 0 0 0 1.5-1.5V14', run: () => api.showMain() },
    { name: 'Minimizar', note: 'Se pega al borde y se aclara', icon: 'M19 4.5v15M5 12h9M10.5 8.5L14 12l-3.5 3.5', run: () => api.ballStick() },
    { name: 'Ocultar por ahora', note: 'Vuelve al abrir la app otra vez', icon: 'M4 12s3-5.5 8-5.5S20 12 20 12s-3 5.5-8 5.5S4 12 4 12ZM5 5l14 14', run: () => api.ballHide() },
    { name: 'Apagar la bolita', note: a ? 'La grabación sigue en la app' : 'Se vuelve a activar en Ajustes', icon: 'M12 4v8M7.5 7a7 7 0 1 0 9 0', run: () => app.save({ ball: 'off', ballOffered: true }) },
  ]);

  function pick(key: string) {
    chosen = key;
    // El modelo empieza a cargarse ya, para que el texto salga antes.
    void api.prepare().catch(() => {});
  }
  async function record() {
    starting = true;
    problem = null;
    const base: Omit<Active, 'title' | 'source' | 'mic'> = { live: true, paused: false, muted: false, session: null };
    if (chosen === MIC) await app.begin(api.startMicrophone, { ...base, title: 'Conversación', source: 'el micrófono', mic: false });
    else if (selected) await app.beginApp(selected);
    starting = false;
    if (app.error) problem = app.error.code === 'micBlocked' ? 'El sistema no deja usar el micrófono. Permítelo en la ventana de la app.' : app.error.message;
    else await api.panelClose();
  }
  async function control(action: 'pause' | 'mute' | 'stop') {
    try {
      await api.control(action);
      if (action === 'stop') await api.panelClose();
    } catch (e) {
      problem = failure(e).message;
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && void api.panelClose()} oncontextmenu={(e) => e.preventDefault()} />

{#snippet head(title: string)}
  <div class="head">
    <h2>{title}</h2>
    <button type="button" class="icon quiet" aria-label="Abrir la ventana" title="Abrir la ventana" onclick={() => api.showMain()}><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.5 5H19v5.5M19 5l-7.5 7.5M10 6H6.5A1.5 1.5 0 0 0 5 7.5v10A1.5 1.5 0 0 0 6.5 19h10a1.5 1.5 0 0 0 1.5-1.5V14" /></svg></button>
    <button type="button" class="icon quiet" aria-label="Cerrar" title="Cerrar" onclick={() => api.panelClose()}><Icon name="close" size={20} /></button>
  </div>
{/snippet}

<div class="space">
  {#key turn}
    <div class={['panel', open && 'grow-in']} role="dialog" aria-label="Transcriptor local" bind:this={box}>
      {#if view?.mode === 'choose'}
        {@render head('¿Qué escucho?')}
        <div role="radiogroup" aria-label="Fuente" class="list">
          {#each shown as x (x.process)}
            <button type="button" role="radio" class={{ 'on': chosen === x.process }} aria-checked={chosen === x.process} onclick={() => pick(x.process)}><Logo source={x} icon={iconOf(x)} /><span class="grow name">{x.name}</span>{#if x.playing}<small>Suena ahora</small>{/if}</button>
          {/each}
          {#if hasMic}<button type="button" role="radio" class={{ 'on': chosen === MIC }} aria-checked={chosen === MIC} onclick={() => pick(MIC)}><Icon name="mic" size={24} /><span class="grow name">Conversación en persona</span></button>{/if}
        </div>
        {#if apps && !apps.length}<p class="soft hint">Cuando algo suene aparecerá aquí.</p>{/if}
        {#if hasMic && chosen !== MIC}<div class="mic"><span class="grow">Incluir mi micrófono</span><Switch on={app.settings.mic} label="Incluir mi micrófono" change={(mic) => app.save({ mic })} /></div>{/if}
        <button type="button" class="pri wide" disabled={starting || (!selected && chosen !== MIC)} onclick={record}>{starting ? 'Preparando' : 'Grabar'}</button>
      {:else if view?.mode === 'session' && a}
        <div class="info"><b>{a.paused ? 'En pausa' : a.live ? `Escuchando ${a.source}` : `Transcribiendo ${a.title}`}</b><small class="num">{a.live ? `${clock(app.elapsed)}${a.mic ? (a.muted ? ', tu micrófono en silencio' : ', con tu micrófono') : ''}` : app.total ? `${clock(app.done)} de ${clock(app.total)}` : clock(app.done)}</small></div>
        {#if app.notices.includes('silent')}<p class="hint warn">No se oye nada. Revisa que la app esté sonando.</p>{/if}
        <div class="row">
          <button type="button" class="sec square" aria-label={a.paused ? 'Continuar' : 'Pausar'} title={a.paused ? 'Continuar' : 'Pausar'} onclick={() => control('pause')}><Icon name={a.paused ? 'play' : 'pause'} /></button>
          {#if a.mic}<button type="button" class={['sec square', a.muted && 'muted']} aria-pressed={a.muted} aria-label={a.muted ? 'Activar mi micrófono' : 'Silenciar mi micrófono'} title={a.muted ? 'Activar mi micrófono' : 'Silenciar mi micrófono'} onclick={() => control('mute')}><Icon name="mic" /></button>{/if}
          <button type="button" class="pri grow" onclick={() => control('stop')}>Terminar</button>
        </div>
        <button type="button" class="link" onclick={() => api.showMain()}>Abrir la ventana</button>
      {:else if view?.mode === 'menu'}
        {#each actions as x (x.name)}
          <button type="button" class="action" onclick={x.run}><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={x.icon} /></svg><span class="grow">{x.name}{#if x.note}<small>{x.note}</small>{/if}</span></button>
        {/each}
      {:else if view?.mode === 'saved'}
        <div class="row"><div class="info grow"><b>Guardado</b><small>{view.detail}</small></div><button type="button" class="pri" onclick={() => api.showMain(view!.session)}>Leer</button></div>
        {#if view.session !== null}<div class="title"><NameField id={view.session} /></div>{/if}
      {:else if view?.mode === 'error'}
        <div class="info"><b>Algo no salió bien</b><small>{view.detail}</small></div>
        <button type="button" class="link" onclick={() => api.showMain()}>Abrir la ventana</button>
      {/if}
      {#if problem}<p class="hint error" role="alert">{problem}</p>{/if}
    </div>
  {/key}
</div>

<style>
  /* El margen es SHADOW en ball.rs. */
  .space { padding: 24px; }
  .panel { padding: 12px; border-radius: 20px; background: var(--c); color: var(--t); box-shadow: 0 0 0 1px var(--l), 0 8px 22px rgba(0, 0, 0, .26); animation-duration: .24s; }
  .title { padding: 6px 12px 8px; }
  .head { display: flex; align-items: center; padding-left: 12px; }
  h2 { flex: 1; font-size: 18px; }
  .list { display: grid; gap: 2px; margin: 4px 0; }
  .list button { display: flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 12px; text-align: left; }
  .list .on { font-weight: 600; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .action { display: flex; align-items: center; gap: 14px; width: 100%; min-height: 52px; padding: 6px 12px; text-align: left; }
  .action svg { flex: none; color: var(--t2); }
  .action small { display: block; }
  small { font-size: 14px; font-weight: 400; color: var(--t2); }
  .mic { display: flex; align-items: center; min-height: 48px; padding: 0 12px; }
  .wide { width: 100%; min-height: 48px; margin-top: 6px; }
  .info { padding: 4px 8px 12px; }
  .info b, .info small { display: block; overflow-wrap: anywhere; }
  .info b { font-weight: 600; }
  .row { gap: 8px; }
  .row .info { padding-bottom: 4px; }
  .row .pri { min-height: 48px; }
  .square { width: 48px; min-height: 48px; padding: 0; flex: none; display: grid; place-items: center; }
  .muted { color: var(--er); }
  .link { width: 100%; margin-top: 4px; padding: 0 8px; text-align: left; }
  .hint { padding: 4px 12px 8px; font-size: 14px; }
  .warn { color: var(--av); }
  .error { color: var(--er); padding-top: 8px; }
</style>
