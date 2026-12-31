<script lang="ts">
  import { api, failure } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import Dialog from '../parts/Dialog.svelte';
  import Mark from '../parts/Mark.svelte';

  let code = $state('');
  let error = $state('');
  let fresh = $state(false);
  const attempt = async (work: Promise<void>) => {
    error = '';
    try {
      await work;
      await app.load();
    } catch (e) {
      error = failure(e).message;
    }
  };
</script>

<form onsubmit={(e) => { e.preventDefault(); void attempt(api.unlock(code)); }}>
  <div class="grow-in"><Mark kind="warning" size={48} /></div>
  <h1 class="e d1">Tu historial está cerrado</h1>
  <p class="e d2 soft">Falta la clave que lo abre, quizá porque cambió tu cuenta de Windows. Escribe el código de recuperación que guardaste.</p>
  <label class="e d3">Código de recuperación<input bind:value={code} autocomplete="off" spellcheck="false" aria-invalid={!!error} aria-describedby="error" /></label>
  <p id="error" class="small" role="alert">{error}</p>
  <div class="row wrap e d4"><button type="submit" class="pri" disabled={!code.trim()}>Abrir mi historial</button><button type="button" class="sec" onclick={() => (fresh = true)}>No tengo el código</button></div>
</form>

{#if fresh}
  <Dialog title="¿Empezar un historial nuevo?" close={() => (fresh = false)}>
    <p class="soft">El anterior no se borra: queda guardado aparte por si encuentras el código.</p>
    <div class="pair"><button type="button" class="sec" onclick={() => (fresh = false)}>Cancelar</button><button type="button" class="pri" onclick={() => { fresh = false; void attempt(api.startOver()); }}>Empezar</button></div>
  </Dialog>
{/if}

<style>
  form { max-width: 480px; margin: 0 auto; padding: 90px 20px 0; }
  h1 { margin: 14px 0 8px; font-size: 30px; }
  label { display: block; margin-top: 24px; font-weight: 500; }
  input { display: block; width: 100%; height: 50px; margin-top: 6px; padding: 0 14px; border: 1px solid var(--l2); border-radius: 14px; background: var(--c); font-variant-numeric: tabular-nums; }
  [aria-invalid=true] { border-color: var(--er); }
  #error { min-height: 24px; margin: 6px 0 14px; color: var(--er); }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-top: 22px; }
</style>
