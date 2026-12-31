<script lang="ts" module>
  import { api, type AppInfo } from '../lib/api';

  // Se pide una sola vez por programa.
  const known = new Map<string, Promise<string | null>>();
  function logo(source: AppInfo) {
    let found = known.get(source.process);
    if (!found) known.set(source.process, (found = api.logo(source).catch(() => null)));
    return found;
  }
</script>

<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';

  /** El logo del programa; mientras llega, o si no tiene, el icono de la app. */
  let { source, icon, size = 24 }: { source: AppInfo; icon: IconName; size?: number } = $props();
</script>

{#await logo(source)}
  <Icon name={icon} {size} />
{:then image}
  {#if image}<img src={image} width={size} height={size} alt="" />{:else}<Icon name={icon} {size} />{/if}
{/await}

<style>
  img { flex: none; display: block; object-fit: contain; }
</style>
