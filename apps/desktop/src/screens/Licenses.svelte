<script lang="ts">
  import { api, failure } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import Ball from '../parts/Ball.svelte';
  import Icon from '../parts/Icon.svelte';

  // Los textos completos solo se cargan al abrir uno.
  const texts = import.meta.glob<string>('../../../../licencias/*.txt', { query: '?raw', import: 'default' });
  interface Entry {
    name: string;
    use: string;
    license: string;
    file: string;
  }
  const groups: { title: string; entries: Entry[] }[] = [
    {
      title: 'Modelos',
      entries: [
        { name: 'Cohere Transcribe 2 y Nano', use: 'Pasan la voz a texto. De Cohere', license: 'Apache 2.0', file: 'apache-2.0' },
        { name: 'Nemotron 3 Diarization', use: 'Separa a las personas. De NVIDIA', license: 'OpenMDW 1.1', file: 'openmdw-1.1' },
        { name: 'Zipformer small', use: 'Reconoce música y sonidos. De k2-fsa', license: 'Apache 2.0', file: 'apache-2.0' },
      ],
    },
    {
      title: 'Motor y audio',
      entries: [
        { name: 'transcribe.cpp y ggml', use: 'Ejecutan los modelos', license: 'MIT', file: 'transcribe' },
        { name: 'sherpa-onnx', use: 'Detecta sonidos', license: 'Apache 2.0', file: 'apache-2.0' },
        { name: 'ONNX Runtime', use: 'Lo usa sherpa-onnx', license: 'MIT', file: 'onnxruntime' },
        { name: 'Symphonia', use: 'Lee audios y videos', license: 'MPL 2.0', file: 'symphonia' },
        { name: 'Opus', use: 'Comprime el audio. De Xiph.Org', license: 'BSD de 3 cláusulas', file: 'opus' },
      ],
    },
    {
      title: 'App',
      entries: [
        { name: 'Tauri', use: 'La ventana', license: 'MIT o Apache 2.0', file: 'tauri' },
        { name: 'Svelte', use: 'La interfaz', license: 'MIT', file: 'svelte' },
        { name: 'SQLite y SQLCipher', use: 'El historial cifrado', license: 'Dominio público y BSD', file: 'sqlcipher' },
        { name: 'Atkinson Hyperlegible Next', use: 'La letra. Del Braille Institute', license: 'OFL 1.1', file: 'tipografia' },
      ],
    },
  ];

  let shown = $state<{ entry: Entry; text: string } | null>(null);
  let dialog = $state<HTMLDialogElement>();
  $effect(() => dialog?.showModal());

  async function open(entry: Entry) {
    try {
      const load = Object.entries(texts).find(([path]) => path.endsWith(`/${entry.file}.txt`))![1];
      shown = { entry, text: await load() };
    } catch (e) {
      app.error = failure(e);
    }
  }
</script>

<div class="box">
  <div class="row e"><button type="button" class="icon quiet back" aria-label="Volver a los ajustes" onclick={() => app.go('settings')}><Icon name="back" size={20} /></button><h1>Licencias</h1></div>
  <div class="own e d1">
    <Ball size={56} />
    <div class="grow"><b>Transcriptor local {app.boot?.version}</b><div class="soft">Software libre de Emilio Bravo, con licencia MIT. Puedes usarlo, cambiarlo y compartirlo.</div></div>
    <button type="button" class="sec" onclick={() => api.openCode()}>Ver el código</button>
  </div>
  <div class="groups e d2">
    {#each groups as g (g.title)}
      <section>
        <h2>{g.title}</h2>
        <ul>
          {#each g.entries as x (x.name)}
            <li><button type="button" aria-label="{x.name}, licencia {x.license}. Ver el texto" onclick={() => open(x)}><span class="grow"><span class="name">{x.name}</span><span class="small soft">{x.use}</span></span><span class="small soft">{x.license}</span><Icon name="next" size={18} /></button></li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
</div>

{#if shown}
  <dialog bind:this={dialog} aria-label="Licencia de {shown.entry.name}" onclose={() => (shown = null)}>
    <div class="head"><div class="grow"><h2>{shown.entry.name}</h2><span class="soft small">{shown.entry.license}</span></div><button type="button" class="icon quiet" aria-label="Cerrar" onclick={() => dialog?.close()}><Icon name="close" size={20} /></button></div>
    <pre lang="en">{shown.text}</pre>
  </dialog>
{/if}

<style>
  .box { max-width: 1000px; margin: 0 auto; }
  .back { margin-left: -12px; }
  .own { display: flex; align-items: center; gap: 20px; margin: 18px 0 28px; padding: 18px 22px; border-radius: 20px; background: var(--h); }
  .own b { font-weight: 600; font-size: 17px; }
  .groups { columns: 2 360px; column-gap: 48px; }
  section { break-inside: avoid; padding-bottom: 26px; }
  section h2 { margin: 0 0 6px 4px; font-size: 17px; }
  ul { margin: 0; padding: 0; list-style: none; border-bottom: 1px solid var(--l); }
  li { border-top: 1px solid var(--l); }
  li button { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 54px; padding: 5px 4px; border-radius: 0; text-align: left; }
  li button:active:not(:disabled) { transform: none; }
  li .name { display: block; font-weight: 500; }
  dialog { width: 720px; max-width: calc(100vw - 40px); height: min(720px, calc(100vh - 60px)); padding: 0; border: 0; border-radius: 22px; background: var(--c); color: var(--t); }
  dialog[open] { display: flex; flex-direction: column; animation: grow .3s var(--ease) both; }
  dialog::backdrop { background: rgba(30, 28, 24, .45); animation: fade .18s both; }
  .head { display: flex; align-items: center; padding: 20px 16px 14px 28px; }
  pre { flex: 1; margin: 0; padding: 4px 28px 28px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; font-size: 15px; line-height: 1.55; }
  @media (max-width: 640px) { .own { flex-wrap: wrap; } }
</style>
