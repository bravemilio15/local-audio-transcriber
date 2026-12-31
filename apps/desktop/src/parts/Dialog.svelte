<script lang="ts">
  import type { Snippet } from 'svelte';
  import Mark from './Mark.svelte';

  let { title, close, children }: { title: string; close: () => void; children: Snippet } = $props();
  let dialog: HTMLDialogElement;
  $effect(() => dialog.showModal());
</script>

<dialog bind:this={dialog} aria-label={title} oncancel={close}>
  <Mark kind="warning" size={40} />
  <h2>{title}</h2>
  {@render children()}
</dialog>

<style>
  dialog { width: 420px; max-width: calc(100vw - 40px); padding: 28px; border: 0; border-radius: 22px; background: var(--c); color: var(--t); }
  dialog[open] { animation: grow .4s var(--ease) both; }
  dialog::backdrop { background: rgba(30, 28, 24, .45); animation: fade .18s both; }
  h2 { margin: 12px 0 6px; }
  @media (prefers-reduced-motion: reduce) { dialog[open] { animation: fade .12s both; } }
</style>
