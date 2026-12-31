<script lang="ts" module>
  // Se recuerda la elección al ir y volver entre secciones.
  let remembered: string | null = null;
</script>

<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { api, type AppInfo, type Device, type Mic } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import Dialog from '../parts/Dialog.svelte';
  import Icon, { type IconName } from '../parts/Icon.svelte';
  import Message from '../parts/Message.svelte';
  import Orb from '../parts/Orb.svelte';
  import Switch from '../parts/Switch.svelte';

  const BROWSERS = ['msedge.exe', 'chrome.exe', 'brave.exe', 'opera.exe', 'firefox.exe'];
  const windows = app.boot?.platform === 'windows';

  let apps = $state<AppInfo[]>([]);
  let mics = $state<Mic[]>([]);
  let device = $state<Device | null>(null);
  let chosen = $state<string | null>(remembered);
  let more = $state(false);
  let asking = $state(false);
  let noMore = $state(true);
  let unfinished = $derived(app.boot?.unfinished[0]);

  // Primero lo que suena; una app elegida no desaparece de la lista aunque calle.
  const shown = $derived(apps.filter((a, i) => i < 6 || a.process === chosen));
  const selected = $derived(apps.find((a) => a.process === chosen));
  const browser = $derived(apps.find((a) => BROWSERS.includes(a.process.toLowerCase())));
  const withMic = $derived(!!selected);

  $effect(() => {
    remembered = chosen;
  });
  $effect(() => {
    if (!windows) return;
    let alive = true;
    const look = async () => {
      try {
        const s = await api.sources();
        if (!alive) return;
        apps = s.apps;
        mics = s.mics;
        const playing = s.apps.filter((a) => a.playing);
        if (chosen === null && playing.length === 1) pick(playing[0]!.process);
      } catch {
        // Se vuelve a intentar en la siguiente vuelta.
      }
    };
    void look();
    const timer = setInterval(() => document.hidden || void look(), 1500);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  });

  function pick(key: string) {
    if (chosen === key) return;
    chosen = key;
    // El modelo empieza a cargarse ya, para que el texto salga antes.
    if (key !== 'tab') void api.prepare().catch(() => {});
  }
  const icon = (a: AppInfo): IconName => (BROWSERS.includes(a.process.toLowerCase()) ? 'browser' : /discord|teams|zoom|whatsapp/i.test(a.process) ? 'headset' : 'app');

  async function chooseFile() {
    const paths = await open({ multiple: true, title: 'Elegir audios o videos', filters: [{ name: 'Audio y video', extensions: ['ogg', 'opus', 'oga', 'mp3', 'm4a', 'aac', 'wav', 'flac', 'mp4', 'mov', 'mkv', 'webm'] }] });
    if (paths?.length) await app.addFiles(paths);
  }
  function go() {
    if (chosen === 'file') return void chooseFile();
    if (!app.settings.consent) return void (asking = true);
    begin();
  }
  function begin() {
    asking = false;
    if (chosen === 'tab') app.go('tab');
    else if (chosen === 'mic') void app.begin(api.startMicrophone, { title: 'Conversación', source: 'el micrófono', mic: false, live: true, paused: false, muted: false, session: null });
    else if (selected) void app.beginApp(selected);
  }
  async function accept() {
    if (noMore) await app.save({ consent: true });
    begin();
  }
  function options() {
    more = !more;
    if (more && !device) api.device().then((d) => (device = d)).catch(() => {});
  }
  const gb = (mb: number) => (mb / 1024).toLocaleString('es', { maximumFractionDigits: 1 });
</script>

<div class="box">
  {#if unfinished}
    <div class="notice">
      <Message kind="warning" title="Quedó una transcripción a medias" text={unfinished.title}>
        {#snippet action()}
          <button type="button" class="sec" onclick={() => app.resume(unfinished)}>Continuar</button>
          <button type="button" onclick={async () => { await api.keepUnfinished(unfinished.id); app.boot!.unfinished = app.boot!.unfinished.slice(1); }}>Más tarde</button>
        {/snippet}
      </Message>
    </div>
  {/if}
  <div class="center"><Orb size={120} /><h1 class="e d1">¿Qué quieres transcribir?</h1></div>
  <div class="list" role="radiogroup" aria-label="Fuente">
    {#each shown as a (a.process)}
      <button type="button" role="radio" class={['e d2 source', chosen === a.process && 'on']} aria-checked={chosen === a.process} onclick={() => pick(a.process)}>
        <Icon name={icon(a)} size={24} />
        <span class="grow"><b>{a.name}</b><small>{icon(a) === 'browser' ? 'Todo lo que suena en el navegador' : icon(a) === 'headset' && !a.playing ? 'Abierta, sin sonido por ahora' : 'Aplicación'}</small></span>
        {#if a.playing}<small>Suena ahora</small>{/if}
      </button>
    {/each}
    {#if windows && browser}
      <button type="button" role="radio" class={['e d3 source', chosen === 'tab' && 'on']} aria-checked={chosen === 'tab'} onclick={() => pick('tab')}>
        <Icon name="tab" size={24} /><span class="grow"><b>Solo una pestaña</b><small>Con la extensión de {browser.name}</small></span>
      </button>
    {/if}
    {#if windows && mics.length}
      <button type="button" role="radio" class={['e d4 source', chosen === 'mic' && 'on']} aria-checked={chosen === 'mic'} onclick={() => pick('mic')}>
        <Icon name="mic" size={24} /><span class="grow"><b>Una conversación en persona</b><small>Con el micrófono</small></span>
      </button>
    {/if}
    <button type="button" role="radio" class={['e d4 source', chosen === 'file' && 'on']} aria-checked={chosen === 'file'} onclick={() => pick('file')}>
      <Icon name="file" size={24} /><span class="grow"><b>Un audio o video</b><small>Elígelo, suéltalo en la ventana o pégalo con Ctrl+V</small></span>
    </button>
  </div>
  {#if windows && !apps.length}<p class="small soft hint">Cuando algo suene en tu PC aparecerá aquí.</p>{/if}

  <div class={['fold', withMic && 'open']}><div><div class="mic">
    <div class="row">
      <Icon name="mic" size={24} />
      <span class="grow"><b>Incluir mi micrófono</b><small>{app.settings.mic ? 'Tu voz se guarda aparte, con el nombre Tú. Usa audífonos.' : 'Para que también salga lo que dices tú'}</small></span>
      <Switch on={app.settings.mic} label="Incluir mi micrófono" change={(mic) => app.save({ mic })} />
    </div>
    <div class={['fold', (withMic && app.settings.mic) && 'open']}><div role="radiogroup" aria-label="Micrófono">
      {#each [{ id: null, name: 'El que use Windows' }, ...mics] as m (m.id)}
        <button type="button" role="radio" class="choice" aria-checked={app.settings.micId === m.id} onclick={() => app.save({ micId: m.id })}><i class={{ 'on': app.settings.micId === m.id }}></i><span class="grow">{m.name}</span></button>
      {/each}
    </div></div>
  </div></div></div>

  <button type="button" class="row quiet more" aria-expanded={more} onclick={options}>Más opciones<span class={['arrow', more && 'up']}><Icon name="down" size={16} /></span></button>
  <div class={['fold', more && 'open']}><div class="options">
    <div class="row"><span class="grow">Separar personas</span><Switch on={app.settings.speakers} label="Separar personas" change={(speakers) => app.save({ speakers })} /></div>
    <div class="row"><span class="grow">Marcar música y sonidos</span><Switch on={app.settings.sounds} label="Marcar música y sonidos" change={(sounds) => app.save({ sounds })} /></div>
    <div class="row"><span class="grow">Guardar el audio, cifrado</span><Switch on={app.settings.keepAudio} label="Guardar el audio" change={(keepAudio) => app.save({ keepAudio })} /></div>
    {#if device}<p class="small soft">{device.name ? `${device.name}: ${gb(device.freeMb)} GB libres de ${gb(device.totalMb)}` : 'Sin tarjeta gráfica dedicada'}</p>{/if}
  </div></div>
  <button type="button" class="pri main e d5" disabled={!chosen || (!selected && !['file', 'tab', 'mic'].includes(chosen))} onclick={go}>{chosen === 'file' ? 'Elegir un archivo' : 'Empezar a transcribir'}</button>
</div>

{#if asking}
  <Dialog title="Avisa antes de grabar" close={() => (asking = false)}>
    <p class="soft">Si vas a transcribir a otras personas, díselo y pide su permiso. En muchos lugares es obligatorio.</p>
    <label class="row"><input type="checkbox" bind:checked={noMore} />No volver a mostrar</label>
    <div class="pair"><button type="button" class="sec" onclick={() => (asking = false)}>Cancelar</button><button type="button" class="pri" onclick={accept}>Entendido</button></div>
  </Dialog>
{/if}

<style>
  .box { max-width: 560px; margin: 0 auto; }
  .notice { margin-bottom: 20px; }
  h1 { margin: 8px 0 20px; }
  .list { display: flex; flex-direction: column; gap: 4px; }
  .source { display: flex; align-items: center; gap: 14px; width: 100%; min-height: 56px; text-align: left; }
  b { display: block; font-weight: 500; }
  small { display: block; font-size: 14px; color: var(--t2); }
  .hint { padding: 10px 16px; }
  .mic { margin-top: 14px; padding: 10px 16px 0; border-top: 1px solid var(--l); }
  .mic > .row { gap: 14px; }
  .choice { display: flex; align-items: center; gap: 12px; width: 100%; padding: 0 12px; text-align: left; }
  .choice i { width: 18px; height: 18px; border-radius: 9px; border: 1.5px solid var(--l2); flex: none; }
  .choice i.on { border: 6px solid var(--ac); }
  .more { gap: 8px; margin-top: 4px; }
  .arrow { transition: transform .24s; }
  .up { transform: rotate(180deg); }
  .options { padding: 0 16px; }
  .main { width: 100%; min-height: 56px; margin-top: 14px; font-size: 18px; }
  label { min-height: 44px; margin: 12px 0 14px; cursor: pointer; }
  input { width: 20px; height: 20px; accent-color: var(--ac); }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
</style>
