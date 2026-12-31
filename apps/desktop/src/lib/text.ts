import type { Segment, SessionInfo } from './api';

export function clock(ms: number): string {
  const s = Math.floor(ms / 1000);
  const two = (n: number) => String(n).padStart(2, '0');
  return s >= 3600 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`;
}

export function duration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.round(s / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')} min`;
}

export function people(n: number): string {
  return n === 1 ? '1 persona' : `${n} personas`;
}

export function day(seconds: number, now = new Date()): string {
  const d = new Date(seconds * 1000);
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(now) - start(d)) / 86_400_000);
  if (days === 0) return 'Hoy';
  if (days === 1) return 'Ayer';
  return d.toLocaleDateString('es', { day: 'numeric', month: 'long', ...(d.getFullYear() !== now.getFullYear() && { year: 'numeric' }) });
}

export function summary(s: SessionInfo): string {
  const parts = [day(s.created), duration(s.duration_ms)];
  if (s.people > 0) parts.push(people(s.people));
  if (s.state === 'failed') parts.push('quedó a medias');
  return parts.join(', ');
}

export function gigabytes(bytes: number): string {
  return bytes >= 1e9 ? `${(bytes / 1e9).toLocaleString('es', { maximumFractionDigits: 2, minimumFractionDigits: 2 })} GB` : `${Math.round(bytes / 1e6)} MB`;
}

/** Quién habla: "mic" es la propia persona; un número, alguien más; null, sin separar. */
export type Who = 'mic' | number | null;

export interface Paragraph {
  key: number;
  who: Who;
  sound: string | null;
  start: number;
  end: number;
  segments: Segment[];
}

export function who(s: Segment): Who {
  return s.track === 'mic' ? 'mic' : s.speaker;
}

/** Junta las frases seguidas de una misma persona en párrafos que se leen cómodos. */
export function paragraphs(segments: Segment[]): Paragraph[] {
  const out: Paragraph[] = [];
  for (const s of segments) {
    const last = out.at(-1);
    const length = last?.segments.reduce((n, x) => n + x.text.length, 0) ?? 0;
    if (last && !last.sound && !s.sound && last.who === who(s) && s.start_ms - last.end < 4000 && length < 500) {
      last.segments.push(s);
      last.end = s.end_ms;
    } else {
      out.push({ key: s.id, who: who(s), sound: s.sound, start: s.start_ms, end: s.end_ms, segments: [s] });
    }
  }
  return out;
}

/** Añade frases en su lugar: la app y el micrófono no llegan en orden. */
export function insert(list: Segment[], added: Segment[]): Segment[] {
  const known = new Set(list.map((s) => s.id));
  const fresh = added.filter((s) => !known.has(s.id));
  return fresh.length ? [...list, ...fresh].sort((a, b) => a.start_ms - b.start_ms || a.id - b.id) : list;
}

export interface Spoken {
  text: string;
  /** Milisegundo en que empieza. */
  at: number;
}

/** Las palabras de una frase con su momento. Si se corrigió el texto, se reparte el tiempo según el largo. */
export function spoken(s: Segment, starts: number[] = []): Spoken[] {
  const words = s.text.split(/\s+/).filter(Boolean);
  if (words.length === starts.length) return words.map((text, i) => ({ text, at: starts[i]! }));
  const total = words.reduce((n, w) => n + w.length + 1, 0);
  let before = 0;
  return words.map((text) => {
    const at = Math.round(s.start_ms + ((s.end_ms - s.start_ms) * before) / total);
    before += text.length + 1;
    return { text, at };
  });
}
