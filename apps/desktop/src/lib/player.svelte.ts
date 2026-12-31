import { api } from './api';

const PIECE = 20_000;

export interface Player {
  readonly playing: boolean;
  /** En milisegundos. */
  readonly position: number;
  readonly total: number;
  /** `null` si no se puede cambiar. */
  readonly speed: number | null;
  toggle(): void;
  play(from: number): void;
  faster(): void;
  close(): void;
}

/** Usa el reproductor de la ventana: sirve para el audio guardado y para el video original. */
export class Media implements Player {
  playing = $state(false);
  position = $state(0);
  speed = $state(1);
  /** Lo que suena trae imagen. */
  picture = $state(false);
  private timer = 0;

  /** `sources`: el primero que se pueda abrir. */
  constructor(
    private element: HTMLVideoElement,
    private sources: string[],
    readonly total: number,
    failed: () => void,
  ) {
    element.onplay = () => {
      this.playing = true;
      clearInterval(this.timer);
      this.timer = window.setInterval(() => this.look(), 80);
    };
    element.onpause = element.onended = () => {
      this.playing = false;
      clearInterval(this.timer);
    };
    element.onseeked = () => this.look();
    element.onloadedmetadata = () => (this.picture = element.videoWidth > 0);
    element.onerror = () => {
      // Un formato que la ventana no sabe leer: se sigue con el audio guardado.
      const [at, was] = [this.position, this.playing];
      this.sources = this.sources.slice(1);
      this.picture = false;
      if (!this.sources.length) return failed();
      this.open();
      if (was) this.play(at);
    };
    this.open();
  }

  private open() {
    this.element.src = this.sources[0]!;
    this.element.playbackRate = this.element.defaultPlaybackRate = this.speed;
  }
  private look() {
    this.position = Math.min(this.total, this.element.currentTime * 1000);
  }

  toggle() {
    if (this.playing) this.element.pause();
    else this.play(this.position >= this.total - 200 ? 0 : this.position);
  }
  play(from: number) {
    this.position = from;
    this.element.currentTime = from / 1000;
    this.playing = true;
    void this.element.play().catch(() => {});
  }
  faster() {
    this.speed = this.speed === 1 ? 1.5 : this.speed === 1.5 ? 2 : 1;
    this.element.playbackRate = this.element.defaultPlaybackRate = this.speed;
  }
  close() {
    clearInterval(this.timer);
    this.element.onerror = null;
    this.element.removeAttribute('src');
    this.element.load();
  }
}

/** Para Linux, donde la ventana no reproduce desde la app: el audio guardado, por tramos de pocos segundos. */
export class Pieces implements Player {
  readonly speed = null;
  playing = $state(false);
  position = $state(0);
  private context: AudioContext | null = null;
  private nodes: AudioBufferSourceNode[] = [];
  private run = 0;
  private timer = 0;

  constructor(
    private id: number,
    readonly total: number,
  ) {}

  toggle() {
    if (this.playing) this.pause();
    else this.play(this.position >= this.total - 200 ? 0 : this.position);
  }

  faster() {}

  play(from: number) {
    void this.start(from);
  }

  private async start(from: number) {
    this.halt();
    const run = ++this.run;
    this.playing = true;
    this.position = from;
    const context = (this.context ??= new AudioContext());
    await context.resume();
    let start = 0; // momento del reloj de audio en que suena `from`
    let next = from;
    const load = async () => {
      if (next >= this.total) return false;
      const at = next;
      next += PIECE;
      const buffer = await context.decodeAudioData(await api.clip(this.id, at, PIECE));
      if (run !== this.run) return false;
      start ||= context.currentTime + 0.05;
      const node = context.createBufferSource();
      node.buffer = buffer;
      node.connect(context.destination);
      node.start(Math.max(context.currentTime, start + (at - from) / 1000));
      this.nodes.push(node);
      return true;
    };
    try {
      await load();
    } catch {
      if (run === this.run) this.pause();
      return;
    }
    let busy = false;
    this.timer = window.setInterval(async () => {
      if (!start) return;
      this.position = Math.min(this.total, from + Math.max(0, context.currentTime - start) * 1000);
      if (this.position >= this.total) return this.pause();
      if (!busy && next - this.position < PIECE / 2) {
        busy = true;
        await load().catch(() => this.pause());
        busy = false;
      }
    }, 100);
  }

  private pause() {
    this.halt();
    this.run++;
    this.playing = false;
  }

  close() {
    this.pause();
    void this.context?.close();
    this.context = null;
  }

  private halt() {
    clearInterval(this.timer);
    this.nodes.forEach((n) => n.stop());
    this.nodes = [];
  }
}
