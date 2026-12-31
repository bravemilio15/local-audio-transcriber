<script lang="ts">
  import { api, type NoticeKind } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { clock, paragraphs } from '../lib/text';
  import Dialog from '../parts/Dialog.svelte';
  import Icon from '../parts/Icon.svelte';
  import Message from '../parts/Message.svelte';
  import Orb from '../parts/Orb.svelte';

  const NOTICES: Record<NoticeKind, { kind: 'warning' | 'error'; title: string; text: string } | null> = {
    silent: { kind: 'warning', title: 'No se oye nada', text: 'Revisa que la app esté sonando y que no esté en silencio en el sistema.' },
    engineRestarting: { kind: 'error', title: 'El motor se cerró', text: 'Tu audio está a salvo. Sigo desde la última frase guardada.' },
    micLost: { kind: 'warning', title: 'Se desconectó el micrófono', text: 'La app se sigue escuchando.' },
    lowDisk: { kind: 'warning', title: 'Queda poco espacio en el disco', text: 'Libera espacio para no tener que cortar la captura.' },
    lowMemory: { kind: 'warning', title: 'Queda poca memoria en la tarjeta', text: 'Uso el modelo ligero para que tu juego siga fluido.' },
    slowDevice: { kind: 'warning', title: 'El texto puede tardar', text: 'Este equipo no tiene una tarjeta gráfica dedicada.' },
    soundBack: null,
    engineBack: null,
  };

  const a = $derived(app.active);
  const quiet = $derived(app.notices.includes('silent'));
  const mood = $derived(a?.paused ? 'paused' : app.notices.includes('engineRestarting') ? 'error' : quiet ? 'paused' : a?.live ? 'live' : 'working');
  const text = $derived(paragraphs(app.lines));
  const percent = $derived(app.total ? Math.min(100, (app.done / app.total) * 100) : null);
  let dropping = $state(false);
  let box: HTMLElement;
  let follow = true;

  // Baja solo si la persona no ha subido a leer.
  $effect(() => {
    const main = box.closest('main')!;
    const watch = () => (follow = main.scrollHeight - main.scrollTop - main.clientHeight < 120);
    main.addEventListener('scroll', watch, { passive: true });
    return () => main.removeEventListener('scroll', watch);
  });
  $effect(() => {
    void app.lines;
    const main = box.closest('main')!;
    if (follow) requestAnimationFrame(() => main.scrollTo({ top: main.scrollHeight, behavior: 'smooth' }));
  });
</script>

<div class="column" bind:this={box}>
  {#if a}
    <header>
      <Orb size={88} {mood} />
      <div class="e grow title">
        <h1>{a.paused ? 'En pausa' : a.live ? `Escuchando ${a.source}` : `Transcribiendo ${a.title}`}</h1>
        <div class="soft num">
          {#if !a.live}{app.total ? `${clock(app.done)} de ${clock(app.total)}` : clock(app.done)}
          {:else if a.paused}Lo que suene ahora no se guarda
          {:else}{clock(app.elapsed)}, {a.mic ? (a.muted ? 'tu micrófono está en silencio' : 'con tu micrófono') : 'sin tu micrófono'}{/if}
        </div>
      </div>
      <div class="row e d1">
        {#if a.mic}
          <button type="button" class="sec icon mute" aria-pressed={a.muted} aria-label={a.muted ? 'Activar mi micrófono' : 'Silenciar mi micrófono'} title={a.muted ? 'Activar mi micrófono' : 'Silenciar mi micrófono'} onclick={() => api.control('mute')} style:color={a.muted ? 'var(--er)' : undefined}>
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3.5a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0v-5a3 3 0 0 1 3-3ZM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3" /><path class={['slash', a.muted && 'muted']} d="M4 4l16 16" /></svg>
          </button>
        {/if}
        <button type="button" class="sec" onclick={() => api.control('pause')}>{a.paused ? 'Continuar' : 'Pausar'}</button>
        <button type="button" class="pri" onclick={() => api.control('stop')}>Terminar</button>
        <button type="button" class="icon quiet" aria-label="Descartar" title="Descartar" onclick={() => (dropping = true)}><Icon name="trash" size={21} /></button>
      </div>
      {#if percent !== null}<div class="bar"><div style:width="{percent}%"></div></div>{/if}
    </header>
    <div class="notices">
      {#each app.notices as n (n)}
        {#if NOTICES[n]}<Message {...NOTICES[n]} close={n === 'engineRestarting' ? undefined : () => app.dismiss(n)} />{/if}
      {/each}
    </div>
    <div class="text" aria-live="polite">
      {#each text as p, i (p.key)}
        <div class={['line', (i === text.length - 1) && 'last']}>
          {#if p.who === 'mic'}<div class="you">Tú</div>{/if}
          {#each p.segments as s (s.id)}<span class="line">{s.text}</span>{' '}{/each}
        </div>
      {:else}
        <p class="soft e d3">{a.live ? 'El texto aparece después de cada frase.' : 'Leyendo el archivo.'}</p>
      {/each}
    </div>
  {/if}
</div>

{#if dropping}
  <Dialog title="¿Descartar esta transcripción?" close={() => (dropping = false)}>
    <p class="soft">Se borran el texto y el audio de esta sesión. No se puede deshacer.</p>
    <div class="pair"><button type="button" class="sec" onclick={() => (dropping = false)}>Seguir</button><button type="button" class="danger fill" onclick={() => { dropping = false; void api.control('cancel'); }}>Descartar</button></div>
  </Dialog>
{/if}

<style>
  header { position: sticky; top: -40px; z-index: 1; display: flex; flex-wrap: wrap; align-items: center; gap: 14px 18px; padding: 12px 0; background: var(--c); transition: background .2s; }
  .title { flex-basis: 200px; }
  h1 { font-size: 22px; overflow: hidden; text-overflow: ellipsis; }
  .bar { flex-basis: 100%; }
  .mute { width: 48px; }
  .slash { stroke-dasharray: 24; stroke-dashoffset: 24; transition: stroke-dashoffset .2s; }
  .slash.muted { stroke-dashoffset: 0; }
  .notices { display: grid; gap: 10px; margin-top: 14px; }
  .text { margin-top: 24px; font-size: 21px; line-height: 1.6; display: flex; flex-direction: column; gap: 14px; }
  .text > div { max-width: 62ch; color: var(--t2); transition: color .3s; }
  .text > .last { color: var(--t); }
  .text span { display: inline; }
  .you { font-size: 15px; font-weight: 600; color: var(--ac); }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-top: 20px; }
  @media (max-width: 640px) { header { top: -28px; } }
</style>
