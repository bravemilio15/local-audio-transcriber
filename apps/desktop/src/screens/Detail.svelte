<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, failure, type Document, type Segment } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { Player } from '../lib/player.svelte';
  import { clock, paragraphs, summary, type Who } from '../lib/text';
  import Icon from '../parts/Icon.svelte';
  import Message from '../parts/Message.svelte';

  let { id }: { id: number } = $props();
  let doc = $state<Document | null>(null);
  let player = $state<Player | null>(null);
  let copied = $state(false);
  let editing = $state(false);

  const text = $derived(doc ? paragraphs(doc.segments) : []);
  const speakers = $derived([...new Set((doc?.segments ?? []).map((s) => s.speaker).filter((n) => n !== null))].sort((a, b) => a - b));
  const several = $derived(speakers.length + (doc?.segments.some((s) => s.track === 'mic') ? 1 : 0) > 1);
  // Al reproducir se resalta la frase que suena.
  const sounding = $derived(player && (player.playing || player.position > 0) ? doc?.segments.findLast((s) => !s.sound && s.start_ms <= player!.position)?.id : undefined);

  async function load() {
    try {
      doc = await api.open(id);
      if (doc.info.has_audio && !player) player = new Player(id, doc.info.duration_ms);
    } catch (e) {
      app.error = failure(e);
      app.screen = 'history';
    }
  }
  $effect(() => {
    void load();
    return () => player?.close();
  });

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

<div class="column">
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
        <input type="range" aria-label="Posición" min="0" max={player.total} step="1000" value={player.position} onchange={(e) => player?.play(Number(e.currentTarget.value))} style:--at="{(player.position / player.total) * 100}%" />
        <span class="small soft num">{clock(player.position)} de {clock(player.total)}</span>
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
    <div class="text e d4">
      {#each text as p (p.key)}
        {#if p.sound}
          <div class="sound small"><Icon name="music" size={16} />{p.sound}, {clock(p.start)} a {clock(p.end)}</div>
        {:else}
          <div class="paragraph">
            <div class="who">{#if several && name(p.who)}<b style:color={color(p.who)}>{name(p.who)}</b>{/if}<span class="soft small num">{clock(p.start)}</span></div>
            <p>{#each p.segments as s (s.id)}{#if editing}<span class="editable" role="textbox" tabindex="0" aria-label="Frase" contenteditable="plaintext-only" onblur={(e) => edit(s, e)}>{s.text}</span>{' '}{:else if player}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions --><span class={['playable', sounding === s.id && 'sounding']} title="Escuchar desde aquí" onclick={() => player?.play(s.start_ms)}>{s.text}</span>{' '}{:else}<span>{s.text}</span>{' '}{/if}{/each}</p>
          </div>
        {/if}
      {:else}
        <p class="soft">No se reconoció ninguna palabra.</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  .back { gap: 6px; margin-left: -12px; padding: 0 12px; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 20px; margin: 6px 0 20px; }
  .name { flex-basis: 260px; }
  .title { width: 100%; margin-left: -8px; padding: 4px 8px; border: 0; border-radius: 10px; background: transparent; font-size: 28px; line-height: 1.2; font-weight: 600; text-overflow: ellipsis; }
  .title:hover { background: var(--h); }
  .copy { min-width: 134px; }
  .player { display: flex; align-items: center; gap: 16px; }
  .round { width: 48px; height: 48px; border-radius: 24px; padding: 0; display: grid; place-items: center; flex: none; }
  input[type=range] { flex: 1; min-width: 0; height: 24px; margin: 0; appearance: none; background: transparent; cursor: pointer; }
  input[type=range]::-webkit-slider-runnable-track { height: 6px; border-radius: 3px; background: linear-gradient(to right, var(--ac) var(--at), var(--p) var(--at)); }
  input[type=range]::-webkit-slider-thumb { appearance: none; width: 16px; height: 16px; margin-top: -5px; border-radius: 8px; background: var(--ac); }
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
  .playable { cursor: pointer; border-radius: 6px; transition: background .25s; }
  .playable:hover { background: var(--h); }
  .sounding { background: var(--s); }
  .editable { border-bottom: 1px dashed var(--l2); border-radius: 4px; }
  .sound { display: flex; align-items: center; gap: 8px; width: fit-content; margin: 8px 0; padding: 6px 12px; border-radius: 10px; background: var(--h); color: var(--t2); }
</style>
