<script lang="ts">
  import type { Snippet } from 'svelte';
  import Mark from './Mark.svelte';

  let { title, close, children, mark = true }: { title: string; close: () => void; children: Snippet; mark?: boolean } = $props();
  let dialog: HTMLDialogElement;
  $effect(() => dialog.showModal());
</script>

<dialog bind:this={dialog} aria-label={title} oncancel={close}>
  {#if mark}<Mark kind="warning" size={40} />{/if}
  <h2 class={{ 'plain': !mark }}>{title}</h2>
  {@render children()}
</dialog>

<style>
  dialog { width: 420px; max-width: calc(100vw - 40px); padding: 28px; border: 0; border-radius: 22px; background: var(--c); color: var(--t); }
  dialog[open] { animation: grow .4s var(--ease) both; }
  dialog::backdrop { background: rgba(30, 28, 24, .45); animation: fade .18s both; }
  h2 { margin: 12px 0 6px; }
  .plain { margin-top: 0; }
  @media (prefers-reduced-motion: reduce) { dialog[open] { animation: fade .12s both; } }
</style>
