<script lang="ts">
  import { api, failure } from '../lib/api';
  import { app } from '../lib/app.svelte';

  let help = $state(false);
  async function install() {
    help = true;
    try {
      await api.installExtension();
    } catch (e) {
      app.error = failure(e);
    }
  }
</script>

<div class="center box">
  <svg class="grow-in" width="260" height="170" viewBox="0 0 260 170" aria-hidden="true"><rect x="10" y="10" width="240" height="150" rx="18" fill="var(--b)" stroke="var(--l2)" stroke-width="1.5" /><path d="M10 52H250" stroke="var(--l)" stroke-width="1.5" /><rect x="26" y="22" width="92" height="20" rx="8" fill="var(--s)" /><rect x="126" y="22" width="52" height="20" rx="8" fill="var(--p)" /><g class="float"><rect x="204" y="17" width="30" height="30" rx="9" fill="var(--ac)" /><path d="M213 29v6M219 25v14M225 29v6" stroke="var(--on)" stroke-width="3" stroke-linecap="round" /></g><rect x="70" y="74" width="120" height="66" rx="10" fill="var(--p)" /><path d="M122 96v22l18-11Z" fill="var(--t2)" /></svg>
  <h1 class="e d1">Ve a la pestaña y pulsa el ícono</h1>
  <p class="e d2 soft">El navegador pide ese clic para proteger tus otras pestañas. La captura empieza sola en cuanto lo pulses.</p>
  <div class="row wait e d3 soft">
    <svg class="spin" width="22" height="22" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9" fill="none" stroke="var(--p)" stroke-width="2.4" /><path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="var(--ac)" stroke-width="2.4" stroke-linecap="round" /></svg>
    Esperando la extensión
  </div>
  <div class="row wrap wait e d4"><button type="button" class="pri" onclick={() => app.go('capture')}>Volver</button><button type="button" class="sec" onclick={install}>Instalar la extensión</button></div>
  <div class={['fold', help && 'open']}><ol>
    <li>Se abrió una carpeta llamada <b>extension</b>. No la cierres.</li>
    <li>En el navegador, escribe <b>edge://extensions</b> o <b>chrome://extensions</b> y activa el <b>modo de desarrollador</b>.</li>
    <li>Pulsa <b>Cargar descomprimida</b> y elige esa carpeta.</li>
    <li>Fija el ícono en la barra y púlsalo en la pestaña que quieras.</li>
  </ol></div>
</div>

<style>
  .box { max-width: 480px; padding-top: 20px; }
  h1 { margin: 22px 0 8px; font-size: 28px; }
  .wait { justify-content: center; margin: 22px 0; }
  ol { margin: 0; padding-left: 22px; text-align: left; display: grid; gap: 8px; }
</style>
