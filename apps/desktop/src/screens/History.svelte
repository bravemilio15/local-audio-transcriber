<script lang="ts">
  import { api, failure, type SessionInfo } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { iconOfSource } from '../lib/sources';
  import { summary } from '../lib/text';
  import Download from '../parts/Download.svelte';
  import Icon from '../parts/Icon.svelte';

  let search = $state('');
  let logos = $state<Record<string, string>>({});
  let items = $state<SessionInfo[] | null>(null);
  let leaving = $state<number | null>(null);
  let undo = $state<number | null>(null);
  let timer = 0;
  let turn = 0;

  void api.logos().then((l) => (logos = l)).catch(() => {});

  async function load() {
    const mine = ++turn;
    try {
      const found = await api.list(search);
      if (mine === turn) items = found; // una búsqueda anterior no pisa a la última
    } catch (e) {
      app.error = failure(e);
      items = [];
    }
  }
  $effect(() => {
    void search;
    const wait = setTimeout(load, search ? 120 : 0);
    return () => clearTimeout(wait);
  });

  let naming = $state<number | null>(null);
  /** Al soltar el campo guarda; Escape lo deja como estaba. */
  async function rename(s: SessionInfo, e: Event) {
    if (naming !== s.id) return;
    naming = null;
    const title = (e.currentTarget as HTMLInputElement).value.trim();
    if (!title || title === s.title) return;
    const before = s.title;
    s.title = title;
    try {
      await api.rename(s.id, title);
    } catch (x) {
      s.title = before;
      app.error = failure(x);
    }
  }
  const ready = (field: HTMLInputElement) => field.select();
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') naming = null;
    if (e.key === 'Enter') (e.currentTarget as HTMLInputElement).blur();
  }

  async function remove(id: number) {
    leaving = id;
    await api.trash(id);
    setTimeout(() => {
      items = items?.filter((s) => s.id !== id) ?? null;
      leaving = null;
    }, 280);
    undo = id;
    clearTimeout(timer);
    timer = window.setTimeout(() => (undo = null), 7000);
  }
  async function restore() {
    if (undo === null) return;
    await api.restore(undo);
    undo = null;
    await load();
  }
</script>

<div class="column">
  <h1 class="e">Historial</h1>
  {#if items && !items.length && !search}
    <div class="center empty">
      <svg class="grow-in" width="110" height="119" viewBox="9 7 46 50" aria-hidden="true"><path d="M21 10H36L49 23V48A6 6 0 0 1 43 54H21A6 6 0 0 1 15 48V16A6 6 0 0 1 21 10Z" fill="var(--p)" /><path d="M22.5 38h.1M28.8 38h.1M35.1 38h.1M41.4 38h.1" stroke="var(--l2)" stroke-width="4" stroke-linecap="round" /></svg>
      <h2 class="e d1">Aún no hay transcripciones</h2>
      <p class="e d2 soft">La primera que guardes aparecerá aquí.</p>
      <button type="button" class="pri e d3" onclick={() => app.go('capture')}>Empezar una</button>
    </div>
  {:else if items}
    <div class="search e d1"><Icon name="search" size={20} /><input type="search" aria-label="Buscar en todo lo transcrito" placeholder="Buscar en todo lo transcrito" bind:value={search} /></div>
    {#each items as s, i (s.id)}
      <div class={[`item e d${Math.min(5, i + 1)}`, leaving === s.id && 'leaving']}>
        {#snippet logo()}{#if logos[s.source]}<img src={logos[s.source]} width="26" height="26" alt={s.source} />{:else}<span class="kind"><Icon name={iconOfSource(s.source)} size={26} /></span>{/if}{/snippet}
        {#if naming === s.id}
          <!-- svelte-ignore a11y_autofocus -->
          <div class="open">{@render logo()}<input class="name" aria-label="Nombre" value={s.title} maxlength="200" autofocus {@attach ready} onblur={(e) => rename(s, e)} onkeydown={key} /></div>
        {:else}
          <button type="button" class="open" onclick={() => app.openDocument(s.id)}>{@render logo()}<span class="grow"><b>{s.title}</b><small>{s.snippet ?? summary(s)}</small></span></button>
        {/if}
        {#if s.state === 'failed' && s.has_audio}<button type="button" class="sec" disabled={!!app.active} onclick={() => app.resume(s)}>Continuar</button>{/if}
        <button type="button" class="icon quiet" aria-label="Cambiar el nombre de {s.title}" title="Cambiar el nombre" onclick={() => (naming = s.id)}><Icon name="edit" size={21} /></button>
        <Download id={s.id} title={s.title} icon />
        <button type="button" class="icon quiet" title="Borrar" aria-label="Borrar {s.title}" onclick={() => remove(s.id)}><Icon name="trash" size={21} /></button>
      </div>
    {:else}
      <p class="soft none">Nada coincide con esa búsqueda.</p>
    {/each}
  {/if}
</div>

{#if undo !== null}
  <div class="toast e" role="status"><span>Transcripción borrada</span><button type="button" onclick={restore}>Deshacer</button></div>
{/if}

<style>
  h1 { margin-bottom: 20px; }
  .empty { padding-top: 60px; }
  .empty h2 { margin: 16px 0 6px; }
  .empty p { margin-bottom: 22px; }
  .search { position: relative; margin-bottom: 16px; color: var(--t2); }
  .search :global(svg) { position: absolute; left: 16px; top: 15px; }
  input { width: 100%; height: 50px; padding: 0 16px 0 46px; border: 1px solid var(--l2); border-radius: 14px; background: var(--c); color: var(--t); }
  .name { height: 44px; padding: 0 12px; font-weight: 500; }
  .item { display: flex; align-items: center; gap: 4px; min-height: 72px; max-height: 120px; border-bottom: 1px solid var(--l); transition: max-height .26s var(--ease), min-height .26s var(--ease), opacity .14s; }
  .leaving { min-height: 0; max-height: 0; opacity: 0; overflow: hidden; }
  .open { display: flex; align-items: center; gap: 14px; flex: 1; min-width: 0; min-height: 68px; padding: 8px 12px; text-align: left; }
  .kind { color: var(--t2); }
  img { flex: none; object-fit: contain; }
  b, small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  b { font-weight: 500; }
  small { font-size: 14px; color: var(--t2); }
  .none { padding: 12px; }
  .toast { position: fixed; left: 50%; bottom: 24px; translate: -50% 0; display: flex; align-items: center; gap: 8px; padding: 5px 6px 5px 18px; border-radius: 16px; background: var(--t); color: var(--b); }
  .toast button, .toast button:hover:not(:disabled) { color: var(--b); background: transparent; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; }
  .toast :focus-visible { outline-color: var(--b); }
</style>
