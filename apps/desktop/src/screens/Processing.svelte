<script lang="ts">
  import type { Step } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import Mark from '../parts/Mark.svelte';
  import Orb from '../parts/Orb.svelte';

  const steps = $derived(
    ([['text', 'Texto completo', true], ['speakers', 'Separando personas', app.settings.speakers], ['sounds', 'Marcando música', app.settings.sounds], ['saving', 'Guardando', true]] as [Step, string, boolean][]).filter((s) => s[2]),
  );
  const at = $derived(steps.findIndex((s) => s[0] === app.step));
</script>

<div class="center box">
  <Orb size={180} mood="working" />
  <h1 class="e d1">Dando los últimos toques</h1>
  <ul>
    {#each steps as [key, name], i (key)}
      <li class={['e d2', i > at && 'soft']}>
        {#if i < at}<span class="grow-in"><Mark kind="ok" size={26} /></span>
        {:else if i === at}<svg class="spin" width="26" height="26" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9" fill="none" stroke="var(--p)" stroke-width="2.4" /><path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="var(--ac)" stroke-width="2.4" stroke-linecap="round" /></svg>
        {:else}<svg width="26" height="26" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9" fill="none" stroke="var(--l2)" stroke-width="1.6" /></svg>{/if}
        {name}
      </li>
    {/each}
  </ul>
</div>

<style>
  .box { max-width: 420px; padding-top: 30px; }
  h1 { margin: 14px 0 26px; font-size: 28px; }
  ul { list-style: none; width: 270px; margin: 0 auto; padding: 0; display: grid; gap: 18px; text-align: left; }
  li { display: flex; align-items: center; gap: 14px; }
</style>
