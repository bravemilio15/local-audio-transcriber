<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, failure, type Settings } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { gigabytes } from '../lib/text';
  import Dialog from '../parts/Dialog.svelte';
  import Help from '../parts/Help.svelte';
  import Switch from '../parts/Switch.svelte';

  type Toggle = 'speakers' | 'keepAudio' | 'sounds' | 'background' | 'autostart';
  const toggles: { key: Toggle; name: string; help: string }[] = [
    { key: 'speakers', name: 'Separar personas', help: 'Distingue hasta ocho voces y les pone nombre. Al terminar, tarda un poco más.' },
    { key: 'sounds', name: 'Marcar música y sonidos', help: 'Anota música, risas o aplausos donde aparecen, para que el texto se entienda mejor.' },
    { key: 'keepAudio', name: 'Guardar el audio', help: 'Te deja volver a escuchar una frase. Se guarda cifrado y ocupa unos 11 MB por hora.' },
    { key: 'background', name: 'Seguir en segundo plano', help: 'Al cerrar la ventana, la app queda junto al reloj. Sin uso, no ocupa la tarjeta gráfica.' },
    { key: 'autostart', name: 'Abrir con Windows', help: 'Arranca en segundo plano, sin mostrar la ventana.' },
  ];
  const themes: [Settings['theme'], string][] = [['system', 'Sistema'], ['light', 'Claro'], ['dark', 'Oscuro']];
  const qualities: [Settings['quality'], string][] = [['auto', 'Automático'], ['large', 'Preciso'], ['light', 'Ligero']];

  const balls: [Settings['ball'], string][] = [['always', 'Siempre'], ['recording', 'Al grabar'], ['off', 'Nunca']];

  let help = $state<string | null>(null);
  let erasing = $state(false);
  let notices = $state<string | null>(null);
  const toggle = (key: string) => (help = help === key ? null : key);
  const missing = $derived(app.boot?.models.largeMissing ?? 0);
  const downloading = $derived(app.download && !app.download.error);

  async function code() {
    const path = await save({ title: 'Guardar el código de recuperación', defaultPath: 'Codigo de recuperacion.txt', filters: [{ name: 'Texto', extensions: ['txt'] }] });
    if (!path) return;
    try {
      await api.saveRecoveryCode(path);
      await app.save({ recoveryShown: true });
    } catch (e) {
      app.error = failure(e);
    }
  }
  async function erase() {
    erasing = false;
    try {
      await api.eraseAll();
      app.go('history');
    } catch (e) {
      app.error = failure(e);
    }
  }
</script>

{#snippet choice(name: string, options: [string, string][], value: string, change: (v: string) => void)}
  <div role="radiogroup" aria-label={name} class="segments" style:--i={options.findIndex((o) => o[0] === value)}>
    <span aria-hidden="true"></span>
    {#each options as [key, label] (key)}<button type="button" role="radio" aria-checked={key === value} class={{ 'chosen': key === value }} onclick={() => change(key)}>{label}</button>{/each}
  </div>
{/snippet}
{#snippet explain(key: string, text: string)}
  <div class={['fold', help === key && 'open']}><div><p class="tip">{text}</p></div></div>
{/snippet}

<div class="box">
  <h1 class="e">Ajustes</h1>
  <div class="item e d1"><div class="row wrap"><b class="grow">Tema</b>{@render choice('Tema', themes, app.settings.theme, (v) => app.save({ theme: v as Settings['theme'] }))}</div></div>
  <div class="item e d2">
    <div class="row wrap"><b>Modelo</b><Help about="Modelo" open={help === 'quality'} toggle={() => toggle('quality')} /><span class="grow"></span>{@render choice('Modelo', qualities, app.settings.quality, (v) => app.save({ quality: v as Settings['quality'] }))}</div>
    {@render explain('quality', 'Automático usa el preciso si cabe en la tarjeta gráfica y, si no, el ligero. El preciso ocupa cerca de 2,9 GB mientras trabaja; el ligero, 0,9 GB.')}
    {#if missing > 0}
      <div class="row small soft">
        {#if downloading}<span class="grow num">Descargando: {gigabytes(app.download!.done)} de {gigabytes(app.download!.total)}</span><button type="button" onclick={() => { app.download = null; void api.cancelDownload(); }}>Pausar</button>
        {:else}<span class="grow">{app.download?.error ?? 'El modelo preciso no está descargado.'}</span><button type="button" class="sec" onclick={() => api.download(true)}>Descargar {gigabytes(missing)}</button>{/if}
      </div>
    {/if}
  </div>
  {#if app.boot?.platform === 'windows'}
    <div class="item e d2">
      <div class="row wrap"><b>Bolita flotante</b><Help about="Bolita flotante" open={help === 'ball'} toggle={() => toggle('ball')} /><span class="grow"></span>{@render choice('Bolita flotante', balls, app.settings.ball, (v) => app.save({ ball: v as Settings['ball'], ballOffered: true }))}</div>
      {@render explain('ball', 'Queda sobre las demás ventanas para grabar con un clic. Arrástrala, lánzala contra un lado para que se quede pegada o suéltale un audio. El clic derecho muestra más opciones. No se ve sobre juegos en pantalla completa exclusiva.')}
      {#if app.settings.ball !== 'off'}
        <div class="row"><span class="grow soft">Ocultarla en capturas y al compartir pantalla</span><Switch on={app.settings.ballPrivate} label="Ocultar la bolita en capturas y al compartir pantalla" change={(ballPrivate) => app.save({ ballPrivate })} /></div>
      {/if}
    </div>
  {/if}
  {#each toggles as t (t.key)}
    <div class="item e d3">
      <div class="row"><b>{t.name}</b><Help about={t.name} open={help === t.key} toggle={() => toggle(t.key)} /><span class="grow"></span><Switch on={app.settings[t.key]} label={t.name} change={(on) => app.save({ [t.key]: on })} /></div>
      {@render explain(t.key, t.help)}
      {#if t.key === 'keepAudio' && app.settings.keepAudio}
        <div class="row wrap days"><span class="grow soft">Borrarlo después de</span>{@render choice('Borrar el audio después de', [['7', '7 días'], ['30', '30 días'], ['90', '90 días'], ['0', 'Nunca']], String(app.settings.audioDays), (v) => app.save({ audioDays: Number(v) }))}</div>
      {/if}
    </div>
  {/each}
  <div class="item e d4">
    <div class="row"><b>Código de recuperación</b><Help about="Código de recuperación" open={help === 'code'} toggle={() => toggle('code')} /><span class="grow"></span><button type="button" class="sec" onclick={code}>Guardar código</button></div>
    {@render explain('code', 'Si reinstalas Windows, este código es la única forma de volver a abrir tu historial. Guárdalo fuera de esta PC.')}
  </div>
  {#if app.boot?.platform === 'windows'}
    <div class="item e d4"><div class="row"><b class="grow">Extensión del navegador</b><button type="button" class="sec" onclick={() => app.go('tab')}>Instalar</button></div></div>
  {/if}
  <div class="row wrap foot e d5">
    <button type="button" class="danger" onclick={() => (erasing = true)}>Borrar todo el historial</button>
    <span class="grow"></span>
    <button type="button" class="quiet" onclick={async () => (notices = notices ? null : await api.licenses())}>Licencias</button>
    <span class="soft small">Versión {app.boot?.version}</span>
  </div>
  {#if notices}<pre class="fade">{notices}</pre>{/if}
</div>

{#if erasing}
  <Dialog title="¿Borrar todo el historial?" close={() => (erasing = false)}>
    <p class="soft">Se borran todos los textos y audios. No se puede deshacer.</p>
    <div class="pair"><button type="button" class="sec" onclick={() => (erasing = false)}>Cancelar</button><button type="button" class="danger fill" onclick={erase}>Borrar todo</button></div>
  </Dialog>
{/if}

<style>
  .box { max-width: 640px; margin: 0 auto; }
  h1 { margin-bottom: 18px; }
  .item { padding: 10px 0; border-bottom: 1px solid var(--l); }
  .item > .row { gap: 4px; min-height: 44px; }
  b { font-weight: 500; }
  .segments { position: relative; display: grid; grid-auto-flow: column; grid-auto-columns: 96px; padding: 3px; border-radius: 13px; background: var(--p); }
  .segments span { position: absolute; top: 3px; bottom: 3px; left: 3px; width: 96px; border-radius: 10px; background: var(--c); transform: translateX(calc(var(--i) * 96px)); transition: transform .26s var(--ease); }
  .segments button, .segments button:hover:not(:disabled) { position: relative; min-height: 38px; padding: 0; background: transparent; }
  .segments .chosen { font-weight: 600; }
  .days { padding-top: 6px; }
  .days .segments { grid-auto-columns: 80px; }
  .days .segments span { width: 80px; transform: translateX(calc(var(--i) * 80px)); }
  .tip { margin: 4px 0 8px; padding: 12px 14px; border-radius: 12px; background: var(--s); font-size: 15px; }
  .foot { padding-top: 18px; }
  .foot .danger { margin-left: -16px; }
  pre { white-space: pre-wrap; padding: 16px; border-radius: 12px; background: var(--b); font-size: 13px; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-top: 22px; }
</style>
