<script lang="ts">
  import { untrack } from 'svelte';
  import { convertFileSrc } from '@tauri-apps/api/core';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { api, failure, type Document, type Segment } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { Media, Pieces, type Player } from '../lib/player.svelte';
  import { clock, paragraphs, spoken, summary, type Who } from '../lib/text';
  import Icon from '../parts/Icon.svelte';
  import Message from '../parts/Message.svelte';
  import Voices from '../parts/Voices.svelte';

  let { id }: { id: number } = $props();
  let doc = $state<Document | null>(null);
  let player = $state.raw<Player | null>(null);
  let video = $state<HTMLVideoElement>();
  let watching = $state(true);
  let linking = $state<string | null>(null);
  let copied = $state(false);
  let editing = $state(false);

  const text = $derived(doc ? paragraphs(doc.segments) : []);
  const speakers = $derived([...new Set((doc?.segments ?? []).map((s) => s.speaker).filter((n) => n !== null))].sort((a, b) => a - b));
  const several = $derived(speakers.length + (doc?.segments.some((s) => s.track === 'mic') ? 1 : 0) > 1);
  const windows = app.boot?.platform !== 'linux';
  const words = $derived(new Map(doc?.segments.map((s, i) => [s.id, spoken(s, doc!.starts[i])])));
  const picture = $derived(player instanceof Media && player.picture);

  async function load() {
    try {
      doc = await api.open(id);
    } catch (e) {
      app.error = failure(e);
      app.screen = 'history';
    }
  }
  $effect(() => {
    void load();
  });
  // Un video se ve desde su archivo; si no está o no se puede leer, suena el audio guardado.
  const source = $derived(doc && `${doc.info.has_audio} ${doc.original?.name} ${doc.original?.video}`);
  $effect(() => {
    if (!source) return;
    const made = untrack(() => {
      const { info, original } = doc!;
      if (!windows) return info.has_audio ? new Pieces(id, info.duration_ms) : null;
      const stored = convertFileSrc(String(id), 'sonido');
      const sources = [...(original?.video ? [`${stored}/original`] : []), ...(info.has_audio ? [stored] : []), ...(original && !original.video ? [`${stored}/original`] : [])];
      return sources.length && video ? new Media(video, sources, info.duration_ms, () => (player = null)) : null;
    });
    player = made;
    return () => made?.close();
  });

  // Se resalta la palabra que suena. Se hace a mano: puede haber decenas de miles.
  let lit: Element | null = null;
  let phrase: Element | null = null;
  let hands = 0;
  $effect(() => {
    const at = player && (player.playing || player.position > 0) ? player.position : null;
    const s = at === null || editing ? undefined : doc?.segments.findLast((s) => !s.sound && s.start_ms <= at);
    const now = s ? document.getElementById(`f${s.id}`) : null;
    const n = s ? words.get(s.id)!.findLastIndex((w) => w.at <= at!) : -1;
    const word = now?.children[Math.max(0, n)] ?? null;
    if (now !== phrase) {
      phrase?.classList.remove('sounding');
      now?.classList.add('sounding');
      phrase = now;
      // Sigue la lectura, salvo que la persona esté mirando otra parte.
      if (now && player?.playing && performance.now() - hands > 5000) now.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
    if (word !== lit) {
      lit?.classList.remove('now');
      word?.classList.add('now');
      lit = word;
    }
  });
  function listenFrom(e: MouseEvent) {
    const at = (e.target as HTMLElement).dataset.at;
    // Al terminar de seleccionar texto también llega un clic.
    if (player && at && getSelection()?.isCollapsed !== false) player.play(Number(at));
  }
  async function link() {
    linking = null;
    const path = await open({ title: 'Elegir el audio o video original' });
    if (typeof path !== 'string') return;
    try {
      await api.link(id, path);
      await load();
    } catch (e) {
      linking = failure(e).message;
    }
  }

  const attempt = (work: Promise<unknown>) => work.catch((e) => (app.error = failure(e)));
  const name = (w: Who) => (w === 'mic' ? 'Tú' : w === null ? null : (doc?.names.find((x) => x[0] === w)?.[1] ?? `Persona ${w}`));
  const color = (w: Who) => (typeof w === 'number' ? `var(--p${((w - 1) % 8) + 1})` : 'var(--t2)');

  async function copy() {
    await attempt(api.export(id, null).then((t) => navigator.clipboard.writeText(t)));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
  async function exportFile() {
    const clean = (doc?.info.title ?? 'transcripcion').replace(/[\\/:*?"<>|]/g, ' ').trim();
    const path = await save({ title: 'Exportar sin cifrar', defaultPath: `${clean}.txt`, filters: [{ name: 'Texto', extensions: ['txt'] }, { name: 'Subtítulos', extensions: ['srt'] }] });
    if (path) await attempt(api.export(id, path));
  }
  function rename(e: Event) {
    const title = (e.currentTarget as HTMLInputElement).value.trim();
    if (doc && title && title !== doc.info.title) {
      doc.info.title = title;
      void attempt(api.rename(id, title));
    }
  }
  function nameSpeaker(speaker: number, e: Event) {
    const value = (e.currentTarget as HTMLInputElement).value.trim();
    if (!doc) return;
    doc.names = [...doc.names.filter((n) => n[0] !== speaker), ...(value ? [[speaker, value] as [number, string]] : [])];
    void attempt(api.nameSpeaker(id, speaker, value));
  }
  async function merge(from: number, e: Event) {
    const into = Number((e.currentTarget as HTMLSelectElement).value);
    if (into) {
      await attempt(api.mergeSpeakers(id, from, into));
      await load();
    }
  }
  function edit(s: Segment, e: Event) {
    const value = (e.currentTarget as HTMLElement).textContent?.trim() ?? '';
    if (value !== s.text) {
      s.text = value;
      void attempt(api.edit(s.id, value));
    }
  }
</script>

<svelte:window onwheel={() => (hands = performance.now())} />

<div class={['column', picture && watching && 'wide']}>
  <div class="page">
  <button type="button" class="row quiet back e" onclick={() => app.go('history')}><Icon name="back" size={18} />Historial</button>
  {#if doc}
    <div class="head e d1">
      <div class="grow name"><input class="title" aria-label="Título" value={doc.info.title} onchange={rename} /><div class="soft small">{summary(doc.info)}</div></div>
      <div class="row"><button type="button" class="pri copy" onclick={copy}>{copied ? 'Copiado' : 'Copiar texto'}</button><button type="button" class="sec" onclick={exportFile}>Exportar</button><button type="button" class={['sec', editing && 'on']} aria-pressed={editing} onclick={() => (editing = !editing)}>{editing ? 'Listo' : 'Corregir'}</button></div>
    </div>
    {#if doc.info.state === 'failed'}
      <Message kind="warning" title="Esta transcripción quedó a medias" text={doc.info.has_audio ? 'El audio está a salvo y se puede terminar.' : undefined}>
        {#snippet action()}{#if doc?.info.has_audio}<button type="button" class="sec" disabled={!!app.active} onclick={() => app.resume(doc!.info)}>Continuar</button>{/if}{/snippet}
      </Message>
    {/if}
    {#if player}
      <div class="player e d2">
        <button type="button" class="pri round" aria-label={player.playing ? 'Pausar' : 'Reproducir'} onclick={() => player?.toggle()}><Icon name={player.playing ? 'pause' : 'play'} /></button>
        <div class="grow">
          <div class="track">
            <Voices segments={doc.segments} total={player.total} position={player.position} {color} />
            <input type="range" aria-label="Posición" min="0" max={player.total} step="100" value={player.position} oninput={(e) => player?.play(Number(e.currentTarget.value))} />
          </div>
          <span class="small soft num">{clock(player.position)} de {clock(player.total)}</span>
        </div>
        {#if player.speed}<button type="button" class="speed num" aria-label="Velocidad {player.speed}" title="Velocidad" onclick={() => player?.faster()}>{String(player.speed).replace('.', ',')}x</button>{/if}
        {#if picture}<button type="button" class="sec" aria-pressed={watching} onclick={() => (watching = !watching)}>{watching ? 'Ocultar video' : 'Ver video'}</button>{/if}
      </div>
    {:else if doc.info.source === 'Archivo' && windows}
      <div class="player missing e d2">
        <Icon name="silent" size={24} />
        <div class="grow"><b>El audio no está guardado</b><div class="soft">{linking ?? 'Si tienes el archivo, vincúlalo para escuchar desde cualquier palabra.'}</div></div>
        <button type="button" class="sec" onclick={link}>Vincular archivo</button>
      </div>
    {/if}
    {#if speakers.length}
      <div class="row wrap people e d3">
        {#each speakers as n (n)}
          <div class="person">
            <i style:background={color(n)}></i>
            <input aria-label="Nombre de la persona {n}" value={name(n)} onchange={(e) => nameSpeaker(n, e)} />
            {#if speakers.length > 1}
              <select aria-label="Unir {name(n)} con otra persona" title="Unir con otra persona" value="" onchange={(e) => merge(n, e)}><option value="" hidden></option><option disabled>Es la misma persona que</option>{#each speakers.filter((x) => x !== n) as x (x)}<option value={x}>{name(x)}</option>{/each}</select>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
    {#if editing}<p class="small soft hint">Toca una frase para corregirla. Se guarda al salir de ella.</p>{/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class={['text e d4', player && !editing && 'playable']} onclick={listenFrom}>
      {#each text as p (p.key)}
        {#if p.sound}
          <div class="sound small"><Icon name="music" size={16} />{p.sound}, {clock(p.start)} a {clock(p.end)}</div>
        {:else}
          <div class="paragraph">
            <div class="who">{#if several && name(p.who)}<b style:color={color(p.who)}>{name(p.who)}</b>{/if}<span class="soft small num">{clock(p.start)}</span></div>
            <p>{#each p.segments as s (s.id)}{#if editing}<span class="editable" role="textbox" tabindex="0" aria-label="Frase" contenteditable="plaintext-only" onblur={(e) => edit(s, e)}>{s.text}</span>{' '}{:else}<span id="f{s.id}">{#each words.get(s.id) ?? [] as w, i (i)}<span data-at={w.at}>{w.text}</span>{' '}{/each}</span>{/if}{/each}</p>
          </div>
        {/if}
      {:else}
        <p class="soft">No se reconoció ninguna palabra.</p>
      {/each}
    </div>
  {/if}
  </div>
  {#if windows}
    <aside aria-label="Video" class={{ 'shown': picture && watching }}>
      <div class="screen">
        <!-- svelte-ignore a11y_media_has_caption -->
        <video bind:this={video} preload="metadata" onclick={() => player?.toggle()}></video>
        <button type="button" class="icon expand" aria-label="Ampliar el video" title="Ampliar" onclick={() => video?.requestFullscreen()}><Icon name="grow" size={20} /></button>
      </div>
      <p class="small soft">Se ve desde tu archivo original. No se copia ni ocupa más espacio.</p>
    </aside>
  {/if}
</div>

<style>
  .back { gap: 6px; margin-left: -12px; padding: 0 12px; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 20px; margin: 6px 0 20px; }
  .name { flex-basis: 260px; }
  .title { width: 100%; margin-left: -8px; padding: 4px 8px; border: 0; border-radius: 10px; background: transparent; font-size: 28px; line-height: 1.2; font-weight: 600; text-overflow: ellipsis; }
  .title:hover { background: var(--h); }
  .copy { min-width: 134px; }
  /* Queda a la vista mientras se lee; `main` tiene 40 px de margen arriba. */
  .player { position: sticky; top: -28px; z-index: 2; display: flex; align-items: center; gap: 14px; padding: 10px 16px 10px 10px; border-radius: 18px; background: var(--h); box-shadow: 0 0 0 8px var(--c); }
  .player .sec, .missing .sec { flex: none; }
  .missing { padding: 14px 16px 14px 20px; }
  .missing b { font-weight: 600; }
  .round { width: 48px; height: 48px; border-radius: 24px; padding: 0; display: grid; place-items: center; flex: none; }
  .track { position: relative; height: 28px; }
  .track input { position: absolute; inset: 0; width: 100%; height: 28px; margin: 0; opacity: 0; cursor: pointer; }
  .track:focus-within { outline: 2px solid var(--ac); outline-offset: 2px; border-radius: 6px; }
  .track:not(:has(input:focus-visible)) { outline: 0; }
  .speed { min-width: 58px; padding: 0 8px; }
  .wide { max-width: 1180px; display: flex; gap: 32px; }
  .page { flex: 1; min-width: 0; }
  aside { display: none; }
  aside.shown { display: block; position: sticky; top: 0; align-self: flex-start; width: 36%; flex: none; animation: fade .3s; }
  .screen { position: relative; border-radius: 16px; overflow: hidden; background: #1E1D1B; }
  video { display: block; width: 100%; max-height: 60vh; cursor: pointer; }
  .expand, .expand:hover:not(:disabled) { position: absolute; right: 8px; bottom: 8px; background: rgba(38, 37, 36, .7); color: #FCFAF5; }
  aside p { margin: 10px 2px 0; }
  @media (max-width: 1007px) { .wide { flex-direction: column-reverse; gap: 16px; } aside.shown { width: 100%; position: static; } video { max-height: 38vh; } }
  .people { margin: 24px 0; }
  .person { display: flex; align-items: center; gap: 10px; height: 44px; padding: 0 8px 0 14px; border-radius: 12px; background: var(--h); }
  .person i { width: 10px; height: 10px; border-radius: 5px; }
  .person input { width: 110px; height: 40px; border: 0; background: transparent; font-weight: 500; }
  select { width: 28px; height: 36px; border: 0; border-radius: 8px; background: transparent; cursor: pointer; }
  option { background: var(--c); }
  .hint { margin: 12px 0; }
  .text { margin-top: 20px; }
  .paragraph { padding: 9px 0; content-visibility: auto; contain-intrinsic-size: auto 90px; }
  .who { display: flex; align-items: baseline; gap: 10px; font-size: 15px; }
  .who b { font-weight: 600; }
  .paragraph p { font-size: 18px; line-height: 1.5; max-width: 62ch; }
  .playable :global([data-at]) { cursor: pointer; border-radius: 6px; }
  .playable :global([data-at]:hover) { text-decoration: underline; text-underline-offset: 4px; }
  .text :global(.sounding) { background: var(--s); border-radius: 6px; }
  .text :global(.now) { background: var(--ac); color: var(--on); box-shadow: 0 0 0 2px var(--ac); }
  .editable { border-bottom: 1px dashed var(--l2); border-radius: 4px; }
  .sound { display: flex; align-items: center; gap: 8px; width: fit-content; margin: 8px 0; padding: 6px 12px; border-radius: 10px; background: var(--h); color: var(--t2); }
</style>
