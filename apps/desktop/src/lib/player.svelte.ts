import { api } from './api';

const PIECE = 20_000;

/** Reproduce el audio guardado por tramos: nunca hay más de unos segundos descifrados en memoria. */
export class Player {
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
    else void this.play(this.position >= this.total - 200 ? 0 : this.position);
  }

  async play(from: number) {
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

  pause() {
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
