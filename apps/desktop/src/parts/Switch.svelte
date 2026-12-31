<script lang="ts">
  let { on, label, change }: { on: boolean; label: string; change: (on: boolean) => void } = $props();
</script>

<button type="button" role="switch" aria-checked={on} aria-label={label} class={{ active: on }} onclick={() => change(!on)}><span><i></i></span></button>

<style>
  button, button:hover:not(:disabled), button:active:not(:disabled) { padding: 0; width: 52px; flex: none; background: transparent; }
  span { display: block; width: 52px; height: 30px; border-radius: 15px; background: var(--l2); transition: background .2s; }
  i { display: block; width: 24px; height: 24px; border-radius: 12px; background: var(--c); transform: translate(3px, 3px); transition: transform .24s var(--ease); }
  .active span { background: var(--ac); }
  .active i { transform: translate(25px, 3px); }
</style>
