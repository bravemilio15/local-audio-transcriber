import { describe, expect, it } from 'vitest';
import type { Segment } from './api';
import { clock, day, duration, gigabytes, insert, paragraphs, spoken } from './text';

const seg = (id: number, start: number, speaker: number | null, text = 'x', extra: Partial<Segment> = {}): Segment => ({
  id, track: 'main', start_ms: start, end_ms: start + 900, speaker, sound: null, text, ...extra,
});

describe('texto', () => {
  it('muestra tiempos y tamaños', () => {
    expect([clock(83_400), clock(3_723_000)]).toEqual(['1:23', '1:02:03']);
    expect([duration(12_000), duration(5_040_000), duration(7_500_000)]).toEqual(['12 s', '1 h 24 min', '2 h 05 min']);
    expect(gigabytes(2_352_361_856)).toBe('2,35 GB');
  });

  it('nombra los días', () => {
    const now = new Date(2026, 11, 31, 1, 0);
    expect(day(new Date(2026, 11, 30, 23, 50).getTime() / 1000, now)).toBe('Ayer');
    expect(day(new Date(2026, 11, 31, 0, 5).getTime() / 1000, now)).toBe('Hoy');
    expect(day(new Date(2025, 4, 3).getTime() / 1000, now)).toContain('2025');
  });

  it('agrupa por persona y separa los sonidos', () => {
    const p = paragraphs([seg(1, 0, 1), seg(2, 1000, 1), seg(3, 2000, 2), seg(4, 3000, null, '', { sound: 'Música' }), seg(5, 4000, 2), seg(6, 4500, null, 'yo', { track: 'mic' })]);
    expect(p.map((x) => [x.who, x.sound, x.segments.length])).toEqual([[1, null, 2], [2, null, 1], [null, 'Música', 1], [2, null, 1], ['mic', null, 1]]);
  });

  it('una pausa larga empieza otro párrafo', () => {
    expect(paragraphs([seg(1, 0, 1), seg(2, 60_000, 1)])).toHaveLength(2);
  });

  it('ordena lo que llega tarde y no repite', () => {
    const list = insert([seg(1, 0, null), seg(3, 5000, null)], [seg(2, 2000, null, 'yo', { track: 'mic' }), seg(3, 5000, null)]);
    expect(list.map((s) => s.id)).toEqual([1, 2, 3]);
  });

  it('sabe cuándo suena cada palabra, también si se corrigió la frase', () => {
    const s = seg(1, 1000, 1, 'hola a todos', { end_ms: 2300 });
    expect(spoken(s, [1000, 1200, 1300]).map((w) => w.at)).toEqual([1000, 1200, 1300]);
    const fixed = spoken({ ...s, text: 'hola  a todas ellas' }, [1000, 1200, 1300]);
    expect(fixed.map((w) => w.text)).toEqual(['hola', 'a', 'todas', 'ellas']);
    expect(fixed.map((w) => w.at)).toEqual([1000, 1342, 1479, 1889]);
    expect(spoken(seg(2, 0, null, ''))).toEqual([]);
  });
});
