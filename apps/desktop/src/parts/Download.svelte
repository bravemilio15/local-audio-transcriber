<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, failure, type About } from '../lib/api';
  import Dialog from './Dialog.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  /** `icon`: solo el dibujo, para la lista del historial. */
  let { id, title, icon = false }: { id: number; title: string; icon?: boolean } = $props();
  let about = $state<About | null>(null);
  let working = $state('');
  let done = $state('');
  let problem = $state('');

  interface Option {
    name: string;
    extension: string;
    picture: IconName;
    run: (path: string) => Promise<unknown>;
  }
  const options = $derived.by(() => {
    if (!about) return [];
    const all: Option[] = [
      { name: 'Texto', extension: 'txt', picture: 'file', run: (p) => api.export(id, p) },
      { name: 'Subtítulos', extension: 'srt', picture: 'file', run: (p) => api.export(id, p) },
    ];
    if (about.audio) all.push({ name: 'Audio', extension: 'ogg', picture: 'music', run: (p) => api.saveAudio(id, p) });
    if (about.original) all.push({ name: about.original.video ? 'Video original' : 'Audio original', extension: about.original.extension, picture: about.original.video ? 'play' : 'music', run: (p) => api.saveOriginal(id, p) });
    return all;
  });

  async function show() {
    done = problem = '';
    try {
      about = await api.about(id);
    } catch (e) {
      problem = failure(e).message;
      about = { title, audio: false, original: null };
    }
  }
  async function get(o: Option) {
    done = problem = '';
    const clean = (about?.title ?? title).replace(/[\\/:*?"<>|]/g, ' ').trim() || 'transcripcion';
    const path = await save({ title: 'Descargar sin cifrar', defaultPath: `${clean}.${o.extension}`, filters: [{ name: o.name, extensions: [o.extension] }] });
    if (!path) return;
    working = o.name;
    try {
      // En Linux el cuadro no agrega la extensión si la persona la borra.
      await o.run(path.toLowerCase().endsWith(`.${o.extension}`) ? path : `${path}.${o.extension}`);
      done = o.name;
    } catch (e) {
      problem = failure(e).message;
    }
    working = '';
  }
</script>

{#if icon}
  <button type="button" class="icon quiet" aria-label="Descargar {title}" title="Descargar" onclick={show}><Icon name="save" size={21} /></button>
{:else}
  <button type="button" class="sec" onclick={show}>Descargar</button>
{/if}

{#if about}
  <Dialog title="Descargar" mark={false} close={() => (about = null)}>
    <p class="soft">Lo descargado no queda cifrado.</p>
    <div class="list">
      {#each options as o (o.name)}
        <button type="button" disabled={!!working} onclick={() => get(o)}><Icon name={o.picture} /><span class="grow">{o.name}</span><span class="soft small">{working === o.name ? 'Guardando' : done === o.name ? 'Listo' : `.${o.extension}`}</span></button>
      {/each}
    </div>
    {#if !about.audio && !about.original}<p class="soft small">El audio de esta transcripción no está guardado.</p>{/if}
    {#if problem}<p class="error small" role="alert">{problem}</p>{/if}
    <button type="button" class="sec wide" onclick={() => (about = null)}>Cerrar</button>
  </Dialog>
{/if}

<style>
  .list { display: grid; gap: 2px; margin: 14px -12px; }
  .list button { display: flex; align-items: center; gap: 14px; min-height: 50px; padding: 0 12px; text-align: left; }
  .wide { width: 100%; margin-top: 12px; }
  .error { color: var(--er); }
</style>
