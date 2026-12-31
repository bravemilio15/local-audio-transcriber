<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';

  let { kind, title, text, action, close }: { kind: 'ok' | 'error' | 'warning'; title: string; text?: string; action?: Snippet; close?: () => void } = $props();
</script>

<div role={kind === 'error' ? 'alert' : 'status'} class="drop {kind}">
  <Mark {kind} />
  <div class="body">
    <b>{title}</b>
    {#if text}<span>{text}</span>{/if}
  </div>
  {@render action?.()}
  {#if close}<button type="button" class="icon" aria-label="Cerrar aviso" onclick={close}><Icon name="close" size={18} /></button>{/if}
</div>

<style>
  div { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 14px; padding: 14px 18px; border-radius: 16px; }
  .body { flex: 1 1 200px; display: block; padding: 0; }
  b { display: block; font-weight: 600; }
  span { font-size: 15px; }
  .ok { background: var(--oks); } .ok b { color: var(--ok); }
  .warning { background: var(--avs); } .warning b { color: var(--av); }
  .error { background: var(--ers); } .error b { color: var(--er); }
</style>
