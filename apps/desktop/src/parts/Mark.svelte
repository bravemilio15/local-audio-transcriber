<script lang="ts">
  /** Cada mensaje tiene su forma, para distinguirlo sin depender del color. */
  let { kind, size = 28 }: { kind: 'ok' | 'error' | 'warning'; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  {#if kind === 'ok'}
    <circle cx="12" cy="12" r="10" fill="var(--ok)" />
    <path class="draw" d="M7.7 12.4l3 3 5.7-6.2" stroke="var(--on)" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" fill="none" />
  {:else if kind === 'error'}
    <path d="M8.9 3.5h6.2L20.5 8.9v6.2L15.1 20.5H8.9L3.5 15.1V8.9Z" fill="var(--er)" stroke="var(--er)" stroke-width="2" stroke-linejoin="round" />
    <path class="draw" d="M9.4 9.4l5.2 5.2M14.6 9.4l-5.2 5.2" stroke="var(--on)" stroke-width="1.9" stroke-linecap="round" fill="none" />
  {:else}
    <path d="M12 4.5L20.5 19H3.5Z" fill="var(--av)" stroke="var(--av)" stroke-width="2.6" stroke-linejoin="round" />
    <path d="M12 9.8v4M12 16.6v.1" stroke="var(--on)" stroke-width="2" stroke-linecap="round" fill="none" />
  {/if}
</svg>

<style>
  svg { flex: none; display: block; }
</style>
