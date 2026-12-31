<script lang="ts">
  /** Círculo con exclamación: al tocarlo se abre la explicación. */
  let { about, open, toggle }: { about: string; open: boolean; toggle: () => void } = $props();
</script>

<button type="button" class="icon" aria-label="Qué es: {about}" aria-expanded={open} onclick={toggle} style:color={open ? 'var(--ac)' : 'var(--t2)'}>
  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="9" stroke-width="1.6" /><path d="M12 7.6v5.2M12 16.2v.1" stroke-width="2" /></svg>
</button>
