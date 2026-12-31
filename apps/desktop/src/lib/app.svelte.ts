import { listen } from '@tauri-apps/api/event';
import { api, failure, type Active, type AppInfo, type Boot, type Download, type Failure, type NoticeKind, type Progress, type Segment, type SessionInfo, type Settings, type Step } from './api';
import { insert } from './text';

export type Screen = 'loading' | 'locked' | 'welcome' | 'capture' | 'file' | 'tab' | 'live' | 'processing' | 'saved' | 'history' | 'detail' | 'settings' | 'licenses';

/** Frases que se muestran en vivo. El resto está en el historial. */
const LIVE_LINES = 200;

class App {
  screen = $state<Screen>('loading');
  boot = $state<Boot | null>(null);
  settings = $state<Settings>({} as Settings);
  active = $state<Active | null>(null);
  lines = $state.raw<Segment[]>([]);
  /** Volumen de la app y del micrófono, de 0 a 1. */
  level = $state.raw({ main: 0, mic: 0 });
  elapsed = $state(0);
  total = $state<number | null>(null);
  done = $state(0);
  notices = $state<NoticeKind[]>([]);
  step = $state<Step>('text');
  saved = $state<Extract<Progress, { type: 'finished' }> | null>(null);
  error = $state<Failure | null>(null);
  download = $state<Download | null>(null);
  update = $state<string | null>(null);
  document = $state<number | null>(null);
  /** Audios que esperan su turno. */
  waiting = $state<string[]>([]);
  /** Audios guardados seguidos, uno tras otro. */
  batch = $state(0);
  private following = false;
  dark = $state(false);
  private system = matchMedia('(prefers-color-scheme: dark)');

  async start() {
    this.system.addEventListener('change', () => this.paint());
    await Promise.all([
      listen<Progress>('progress', (e) => this.onProgress(e.payload)),
      listen<Active>('controls', (e) => (this.active = e.payload)),
      listen<string>('failed', (e) => this.fail({ code: 'other', message: e.payload })),
      listen('cancelled', () => this.reset('capture')),
      listen<Download>('download', (e) => this.onDownload(e.payload)),
      listen('queue', () => this.readQueue()),
      // Otra ventana o el menú junto al reloj cambió un ajuste.
      listen<Settings>('settings', (e) => {
        this.settings = e.payload;
        this.paint();
      }),
      listen<string>('update', (e) => (this.update = e.payload)),
    ]);
    await this.load();
    await this.readQueue();
  }

  async load() {
    try {
      const boot = await api.boot();
      this.boot = boot;
      this.settings = boot.settings;
      this.paint();
      if (boot.locked) this.screen = 'locked';
      else if (boot.active) await this.join(boot.active);
      else if (!boot.models.usable) this.screen = 'welcome';
      else this.screen = 'capture';
    } catch (e) {
      this.error = failure(e);
      this.screen = 'capture';
    }
  }

  /** La ventana se abrió con algo ya en marcha: recupera lo que lleva. */
  private async join(active: Active) {
    this.active = active;
    // Si otro audio empieza solo, no se interrumpe lo que la persona está leyendo.
    if (!this.following || !['history', 'detail', 'settings', 'licenses'].includes(this.screen)) this.screen = 'live';
    this.following = false;
    if (active.session !== null) {
      const doc = await api.open(active.session);
      this.lines = insert(doc.segments, this.lines).slice(-LIVE_LINES);
    }
  }

  go(screen: Screen) {
    // Con algo en marcha, "Capturar" lleva a verlo.
    this.screen = screen === 'capture' && this.active ? 'live' : screen;
    this.error = null;
  }

  openDocument(id: number) {
    this.document = id;
    this.go('detail');
  }

  private clean() {
    this.lines = [];
    this.elapsed = this.done = 0;
    this.total = this.saved = null;
    this.notices = [];
    this.step = 'text';
  }

  async begin(start: () => Promise<void>, active: Active) {
    this.clean();
    this.error = null;
    this.batch = 0;
    try {
      this.active = active;
      this.screen = 'live';
      await start();
    } catch (e) {
      this.fail(failure(e));
    }
  }

  beginApp(source: AppInfo) {
    return this.begin(() => api.startApp(source), { title: source.name, source: source.name, mic: this.settings.mic, live: true, paused: false, muted: false, session: null });
  }

  /** Audios elegidos, soltados o pegados: empiezan ya o esperan su turno. */
  async addFiles(paths: string[]) {
    this.error = null;
    await api.addFiles(paths);
  }

  /** Lo copiado puede ser un archivo o un audio que solo existe en el portapapeles. */
  async paste(files: File[]) {
    try {
      this.error = null;
      if (await api.paste()) return;
      for (const f of files) await api.addAudio(f.name, await f.arrayBuffer());
      if (!files.length) this.error = { code: 'other', message: 'Lo que copiaste no es un audio ni un video.' };
    } catch (e) {
      this.error = failure(e);
    }
  }

  /** La bolita pidió abrir una transcripción en esta ventana. */
  async followGoto() {
    const open = async () => {
      const id = await api.takeGoto();
      if (id !== null) this.openDocument(id);
    };
    await listen('goto', open);
    await open();
  }

  /** Olvida lo último guardado y vuelve al principio. */
  forget() {
    this.saved = this.error = null;
    if (!this.active) this.screen = 'capture';
  }

  private async readQueue() {
    const { waiting, problem } = await api.queue();
    this.waiting = waiting;
    if (problem) this.error = { code: 'other', message: problem };
    // Se vació la espera justo cuando terminaba otro audio.
    if (!waiting.length && !this.active && this.saved && this.screen === 'processing') this.screen = 'saved';
  }

  resume(s: SessionInfo) {
    if (this.boot) this.boot.unfinished = this.boot.unfinished.filter((u) => u.id !== s.id);
    return this.begin(() => api.retry(s.id), { title: s.title, source: s.source, mic: false, live: false, paused: false, muted: false, session: s.id });
  }

  async save(change: Partial<Settings>) {
    const before = { ...this.settings };
    Object.assign(this.settings, change);
    this.paint();
    try {
      await api.saveSettings($state.snapshot(this.settings));
    } catch (e) {
      Object.assign(this.settings, before);
      this.paint();
      this.error = failure(e);
    }
  }

  dismiss(notice: NoticeKind) {
    this.notices = this.notices.filter((n) => n !== notice);
  }

  private fail(error: Failure) {
    this.reset('capture');
    this.error = error;
  }

  private reset(screen: Screen) {
    this.active = null;
    this.following = this.waiting.length > 0;
    this.level = { main: 0, mic: 0 };
    if (this.screen === 'live' || this.screen === 'processing') this.screen = screen;
  }

  private paint() {
    this.dark = this.settings.theme === 'dark' || (this.settings.theme !== 'light' && this.system.matches);
    document.documentElement.dataset.theme = this.dark ? 'dark' : 'light';
  }

  private onDownload(d: Download) {
    this.download = d;
    if (!d.finished) return;
    this.download = null;
    if (this.screen === 'welcome') void this.load();
    else void api.boot().then((b) => (this.boot = b));
  }

  private onProgress(p: Progress) {
    switch (p.type) {
      case 'started':
        // Empezó desde el navegador o con un archivo: la ventana aún no lo sabe.
        if (!this.active) {
          this.clean();
          if (!this.following) this.batch = 0;
        }
        this.total = p.totalMs;
        if (!this.active) void api.boot().then((b) => b.active && this.join(b.active));
        else this.active.session = p.session;
        break;
      case 'level':
        this.level = { main: p.level, mic: p.mic };
        this.elapsed = p.elapsedMs;
        break;
      case 'lines':
        this.lines = insert(this.lines, p.segments).slice(-LIVE_LINES);
        this.done = Math.max(this.done, p.doneMs);
        break;
      case 'notice':
        this.onNotice(p.notice);
        break;
      case 'step':
        this.step = p.step;
        if (this.screen === 'live') this.screen = 'processing';
        break;
      case 'finished':
        this.saved = p;
        if (p.state === 'failed') {
          this.reset('capture');
          this.error = { code: 'engine', message: p.message ?? 'La transcripción no terminó.' };
        } else {
          this.batch += 1;
          // Con otro en espera se pasa directo a él.
          this.reset(this.waiting.length ? 'processing' : 'saved');
        }
    }
  }

  private onNotice(n: NoticeKind) {
    // Lo que se resuelve quita su propio aviso.
    if (n === 'soundBack') return this.dismiss('silent');
    if (n === 'engineBack') return this.dismiss('engineRestarting');
    if (!this.notices.includes(n)) this.notices = [...this.notices, n];
    if (n === 'lowMemory' || n === 'slowDevice') setTimeout(() => this.dismiss(n), 9000);
  }
}

export const app = new App();
