<script lang="ts">
  import { app, type Screen } from './lib/app.svelte';
  import { api } from './lib/api';
  import Icon, { type IconName } from './parts/Icon.svelte';
  import Message from './parts/Message.svelte';
  import Waiting from './parts/Waiting.svelte';
  import Capture from './screens/Capture.svelte';
  import Detail from './screens/Detail.svelte';
  import History from './screens/History.svelte';
  import Live from './screens/Live.svelte';
  import Locked from './screens/Locked.svelte';
  import Processing from './screens/Processing.svelte';
  import Saved from './screens/Saved.svelte';
  import Settings from './screens/Settings.svelte';
  import Tab from './screens/Tab.svelte';
  import Welcome from './screens/Welcome.svelte';

  const nav: { name: string; icon: IconName; screen: Screen; also: Screen[] }[] = [
    { name: 'Capturar', icon: 'capture', screen: 'capture', also: [] },
    { name: 'Historial', icon: 'history', screen: 'history', also: ['detail'] },
    { name: 'Ajustes', icon: 'settings', screen: 'settings', also: [] },
  ];
  const current = $derived(Math.max(0, nav.findIndex((n) => n.screen === app.screen || n.also.includes(app.screen))));

  let dropping = $state(false);

  $effect(() => {
    void app.start().then(() => app.followGoto());
    // Soltar un archivo en cualquier parte de la ventana.
    if (!('__TAURI_INTERNALS__' in window)) return;
    const listening = import('@tauri-apps/api/webview').then(({ getCurrentWebview }) =>
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        const free = !['locked', 'loading'].includes(app.screen);
        if (payload.type === 'enter') dropping = free;
        else if (payload.type === 'leave') dropping = false;
        else if (payload.type === 'drop') {
          dropping = false;
          if (free && payload.paths.length) void app.addFiles(payload.paths);
        }
      }),
    );
    return () => void listening.then((stop) => stop());
  });

  function paste(e: ClipboardEvent) {
    const files = [...(e.clipboardData?.files ?? [])];
    // En un campo de texto se pega como siempre.
    const writing = (e.target as HTMLElement).closest('input, textarea, [contenteditable]');
    if ((writing && !files.length) || ['locked', 'loading'].includes(app.screen)) return;
    e.preventDefault();
    void app.paste(files);
  }
</script>

<svelte:window onpaste={paste} />

{#if app.screen === 'loading'}
  <div></div>
{:else if app.screen === 'locked'}
  <main class="alone"><Locked /></main>
{:else}
  <div class="layout">
    <nav aria-label="Principal">
      <div class="brand">
        <svg width="36" height="36" viewBox="0 0 64 64" aria-hidden="true"><rect width="64" height="64" rx="15" fill="#2F5F8A" /><path d="M21 10H36L49 23V48A6 6 0 0 1 43 54H21A6 6 0 0 1 15 48V16A6 6 0 0 1 21 10Z" fill="#FCFAF5" /><path d="M36 10L49 23H40A4 4 0 0 1 36 19Z" fill="#A9C9E4" /><path d="M22.5 37V39M28.8 31V45M35.1 34.5V41.5M41.4 37V39" stroke="#2F5F8A" stroke-width="4.4" stroke-linecap="round" fill="none" /></svg>
        <span class="text">Transcriptor local</span>
      </div>
      <div class="items" style:--i={current}>
        <span class="pill" aria-hidden="true"></span>
        {#each nav as n, i (n.name)}
          <button type="button" aria-label={n.name} aria-current={i === current ? 'page' : undefined} disabled={app.screen === 'welcome'} onclick={() => app.go(n.screen)}><Icon name={n.icon} /><span class="text">{n.name}</span></button>
        {/each}
      </div>
      <div class="text foot">Todo se queda en este equipo.</div>
    </nav>
    <main>
      {#if app.update}
        <div class="column top">
          <Message kind="ok" title="Hay una versión nueva" text="Actualiza cuando quieras." close={() => (app.update = null)}>
            {#snippet action()}<button type="button" class="sec" onclick={() => api.openReleases()}>Ver</button>{/snippet}
          </Message>
        </div>
      {/if}
      {#if app.error}
        <div class="column top">
          <Message kind="error" title={app.error.code === 'micBlocked' ? 'Windows bloquea el micrófono' : app.error.code === 'diskFull' ? 'No queda espacio en el disco' : 'Algo no salió bien'} text={app.error.code === 'micBlocked' ? 'Permite que las aplicaciones de escritorio lo usen.' : app.error.message} close={() => (app.error = null)}>
            {#snippet action()}
              {#if app.error?.code === 'micBlocked'}<button type="button" class="sec" onclick={() => api.openMicSettings()}>Abrir ajustes</button>{/if}
              {#if app.saved?.state === 'failed'}<button type="button" class="sec" onclick={() => app.go('history')}>Ver en el historial</button>{/if}
            {/snippet}
          </Message>
        </div>
      {/if}
      {#key app.screen === 'detail' ? app.document : app.screen}
        {#if app.screen === 'welcome'}<Welcome />
        {:else if app.screen === 'capture'}<Capture />
        {:else if app.screen === 'tab'}<Tab />
        {:else if app.screen === 'live'}<Live />
        {:else if app.screen === 'processing'}<Processing />
        {:else if app.screen === 'saved'}<Saved />
        {:else if app.screen === 'history'}<History />
        {:else if app.screen === 'detail' && app.document !== null}<Detail id={app.document} />
        {:else if app.screen === 'settings'}<Settings />
        {/if}
      {/key}
      {#if app.waiting.length}<Waiting />{/if}
    </main>
  </div>
{/if}

{#if dropping}
  <div class="drop-zone fade">
    <div class="grow-in">
      <svg class="float" width="104" height="112" viewBox="9 7 46 50" aria-hidden="true"><path d="M21 10H36L49 23V48A6 6 0 0 1 43 54H21A6 6 0 0 1 15 48V16A6 6 0 0 1 21 10Z" fill="var(--ac)" /><path d="M22.5 37V39M28.8 31V45M35.1 34.5V41.5M41.4 37V39" stroke="var(--on)" stroke-width="4" stroke-linecap="round" fill="none" /></svg>
      <h1>Suelta aquí tus audios o videos</h1>
      <p>Notas de voz de WhatsApp, MP3, MP4. Pueden durar horas.</p>
    </div>
  </div>
{/if}

<style>
  .layout { display: flex; height: 100%; }
  nav { width: 216px; flex: none; padding: 24px 14px; display: flex; flex-direction: column; }
  .brand { display: flex; align-items: center; gap: 12px; padding: 0 6px 26px; font-weight: 600; line-height: 1.2; }
  .brand svg { flex: none; }
  .items { position: relative; display: flex; flex-direction: column; gap: 4px; }
  .pill { position: absolute; left: 0; top: 0; width: 100%; height: 44px; border-radius: 12px; background: var(--s); transform: translateY(calc(var(--i) * 48px)); transition: transform .32s var(--ease); }
  .items button { position: relative; display: flex; align-items: center; gap: 12px; width: 100%; padding: 0 12px; text-align: left; }
  .items button[aria-current=page] { background: transparent; font-weight: 600; }
  .foot { margin-top: auto; padding: 24px 12px 0; font-size: 14px; color: var(--t2); }
  main { flex: 1; min-width: 0; overflow-y: auto; background: var(--c); padding: 40px 48px; transition: background .2s; }
  .alone { height: 100%; }
  .top { margin-bottom: 24px; }
  .drop-zone { position: fixed; inset: 0; z-index: 5; padding: 24px; background: var(--c); }
  .drop-zone > div { height: 100%; border: 2px dashed var(--ac); border-radius: 24px; background: var(--s); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; text-align: center; padding: 24px; }
  @media (max-width: 1007px) {
    nav { width: 76px; }
    .text { display: none; }
    .items button { justify-content: center; padding: 0; }
  }
  @media (max-width: 640px) {
    .layout { flex-direction: column; }
    nav { width: 100%; padding: 10px 16px; flex-direction: row; align-items: center; justify-content: space-between; }
    .brand { padding: 0; }
    .items { flex-direction: row; }
    .items button, .pill { width: 52px; }
    .pill { transform: translateX(calc(var(--i) * 56px)); }
    main { padding: 28px 20px; }
  }
</style>
