<script lang="ts">
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';

  const SHOWN = 3;
  const n = $derived(app.waiting.length);
  const names = $derived(app.waiting.slice(0, SHOWN).join(', ') + (n > SHOWN ? ` y ${n - SHOWN} más` : ''));
</script>

<aside class="e d2" aria-label="En espera">
  <div class="grow">
    <b>{n === 1 ? 'Sigue otro audio' : `Siguen ${n} audios`}</b>
    <small>{names}</small>
    {#if app.screen === 'welcome'}<small>Empiezan solos cuando el modelo esté listo.</small>{/if}
  </div>
  <button type="button" class="sec" onclick={() => api.clearQueue()}>{n === 1 ? 'Quitar' : 'Quitar todos'}</button>
</aside>

<style>
  aside { display: flex; align-items: center; gap: 16px; max-width: 760px; margin: 32px auto 0; padding: 14px 18px; border-radius: 16px; background: var(--s); }
  .grow { min-width: 0; }
  b, small { display: block; }
  small { overflow-wrap: anywhere; color: var(--t2); }
</style>
