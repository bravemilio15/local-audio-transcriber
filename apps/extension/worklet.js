// Junta 200 ms de audio en enteros de 16 bits.
class Pcm extends AudioWorkletProcessor {
  constructor() {
    super();
    this.buffer = new Int16Array(3200);
    this.used = 0;
  }

  process([input]) {
    const channel = input[0];
    if (!channel) return true;
    for (const v of channel) {
      this.buffer[this.used++] = Math.max(-1, Math.min(1, v)) * 32767;
      if (this.used === this.buffer.length) {
        const full = this.buffer.buffer;
        this.port.postMessage(full, [full]);
        this.buffer = new Int16Array(3200);
        this.used = 0;
      }
    }
    return true;
  }
}
registerProcessor('pcm', Pcm);
