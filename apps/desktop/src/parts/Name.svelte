<script lang="ts">
  import { api, failure } from '../lib/api';

  /** El nombre de una transcripción recién guardada, para cambiarlo ahí mismo. */
  let { id, wide = false }: { id: number; wide?: boolean } = $props();
  let title = $state('');
  let kept = '';
  let saved = $state(false);
  let problem = $state('');

  $effect(() => {
    saved = false;
    void api.about(id).then((a) => (title = kept = a.title)).catch(() => {});
  });
  async function keep() {
    const wanted = title.trim();
    if (!wanted) title = kept;
    if (!wanted || wanted === kept) return;
    try {
      await api.rename(id, wanted);
      [kept, saved, problem] = [wanted, true, ''];
    } catch (e) {
      problem = failure(e).message;
    }
  }
  // Al irse a otra pantalla sin salir antes del campo, lo escrito también cuenta.
  $effect(() => () => void keep());
</script>

<label class={{ 'wide': wide }}>
  <span class="soft small">{problem || (saved ? 'Nombre guardado' : 'Nombre')}</span>
  <input bind:value={title} maxlength="200" spellcheck="false" onfocus={(e) => e.currentTarget.select()} oninput={() => (saved = false)} onblur={keep} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
</label>

<style>
  label { display: grid; gap: 4px; text-align: left; }
  input { width: 100%; height: 46px; padding: 0 14px; border: 1px solid var(--l2); border-radius: 12px; background: var(--c); font-weight: 500; user-select: text; }
  .wide { width: min(360px, 100%); margin: 22px auto 0; }
</style>
