<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { api, failure, type Device } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { gigabytes } from '../lib/text';
  import Orb from '../parts/Orb.svelte';

  let device = $state<Device | null>(null);
  let copying = $state(false);
  let running = $state(app.boot?.models.downloading ?? false);
  const d = $derived(app.download);
  // El modelo grande solo se ofrece si la tarjeta puede con él.
  const large = $derived(!!device && !device.slow && device.totalMb >= 5500);
  const total = $derived(d?.total ?? (large ? app.boot?.models.largeMissing : app.boot?.models.lightMissing) ?? 0);
  const done = $derived(d?.done ?? 0);
  const percent = $derived(total ? Math.min(100, Math.floor((done / total) * 100)) : 0);

  $effect(() => {
    api.device().then((x) => (device = x)).catch(() => (device = { name: null, totalMb: 0, freeMb: 0, slow: true }));
  });
  $effect(() => {
    if (d?.error || d?.finished) running = false;
  });

  async function begin() {
    running = true;
    app.download = null;
    await api.download(large);
  }
  async function fromFolder() {
    const folder = await open({ directory: true, title: 'Carpeta con los modelos' });
    if (!folder) return;
    running = copying = true;
    app.download = null;
    try {
      const found = await api.importModels(folder);
      if (!found) app.error = { code: 'other', message: 'En esa carpeta no hay modelos que la app reconozca.' };
      await refresh();
    } catch (e) {
      app.error = failure(e);
    }
    app.download = null;
    running = copying = false;
  }
  async function refresh() {
    app.boot = await api.boot();
    if (app.boot.models.usable) app.go('capture');
  }
</script>

<div class="center box">
  <Orb size={200} mood="loading" fill={running || done ? percent / 100 : 1} label="Descarga" />
  <h1 class="e d1">{running ? 'Preparando la app' : 'Primero, el modelo'}</h1>
  <p class="e d2 soft">Se descarga una sola vez. Después todo funciona sin internet.</p>
  {#if running || done}
    <div class="bar e d3"><div style:width="{percent}%"></div></div>
    <div class="row small soft num"><span class="grow left">{gigabytes(done)} de {gigabytes(total)}</span><span>{percent} %</span></div>
  {/if}
  {#if d?.error}<p class="error small" role="alert">{d.error}</p>{/if}
  <div class="row wrap actions e d4">
    {#if copying}
      <p class="small soft">Copiando y comprobando los modelos. No cierres la app.</p>
    {:else if running}
      <button type="button" class="sec" onclick={() => { running = false; void api.cancelDownload(); }}>Pausar</button>
    {:else}
      <button type="button" class="pri" disabled={!device} onclick={begin}>{done ? 'Continuar' : `Descargar ${gigabytes(total)}`}</button>
      <button type="button" class="sec" onclick={fromFolder}>Ya los tengo en una carpeta</button>
    {/if}
  </div>
  {#if device && !running}
    <p class="small soft e d5">{device.name ? `Tu tarjeta: ${device.name}` : 'Sin tarjeta gráfica dedicada: se usará el modelo ligero, un poco más lento.'}</p>
  {/if}
</div>

<style>
  .box { max-width: 460px; padding-top: 40px; }
  h1 { margin: 18px 0 8px; }
  .bar { margin: 28px 0 10px; }
  .left { text-align: left; }
  .actions { justify-content: center; margin: 24px 0 18px; }
  .error { margin-top: 12px; color: var(--er); }
</style>
