<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { duration, people } from '../lib/text';

  const s = $derived(app.saved);
</script>

{#if s}
  <div class="center box">
    <svg class="grow-in" width="132" height="143" viewBox="9 7 46 50" aria-hidden="true"><path d="M21 10H36L49 23V48A6 6 0 0 1 43 54H21A6 6 0 0 1 15 48V16A6 6 0 0 1 21 10Z" fill="var(--ok)" /><path d="M36 10L49 23H40A4 4 0 0 1 36 19Z" fill="var(--c)" opacity=".45" /><path class="draw" d="M24.5 39l5.2 5.2 10-11" fill="none" stroke="var(--on)" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" /></svg>
    <h1 class="e d2">{app.batch > 1 ? `${app.batch} audios guardados` : 'Guardado'}</h1>
    <p class="e d3 soft">{#if app.batch <= 1}{duration(s.durationMs)}{s.people ? `, ${people(s.people)}` : ''}. {/if}Cifrado en este equipo.</p>
    {#if s.message}<p class="small soft">{s.message}</p>{/if}
    <div class="row wrap e d4">{#if app.batch > 1}<button type="button" class="pri" onclick={() => app.go('history')}>Ver en el historial</button>{:else}<button type="button" class="pri" onclick={() => app.openDocument(s.session)}>Leer la transcripción</button>{/if}<button type="button" class="sec" onclick={() => app.go('capture')}>Otra captura</button></div>
  </div>
{/if}

<style>
  .box { max-width: 420px; padding-top: 70px; }
  h1 { margin: 20px 0 6px; }
  .row { justify-content: center; margin-top: 26px; }
</style>
