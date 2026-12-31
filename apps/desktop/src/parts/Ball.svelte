<script lang="ts">
  import icon from '../../../../docs/diseno/icono.svg';

  /** El icono de la app: la bolita con sus ondas. */
  let { size }: { size: number } = $props();
</script>

<img src={icon} width={size} height={size} alt="" />

<style>
  img { flex: none; display: block; }
</style>
