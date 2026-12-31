use std::collections::VecDeque;

use crate::SAMPLE_RATE;

const FRAME: usize = SAMPLE_RATE / 50; // 20 ms
const SILENCE: f32 = 0.0008; // por debajo no hay ni ruido de fondo
const MIN: usize = 4 * 50;
const COMFORT: usize = 12 * 50;
const MAX: usize = 25 * 50;

/// Un trozo listo para transcribir.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub start: usize,
    pub pcm: Vec<f32>,
}

impl Cut {
    pub fn end(&self) -> usize {
        self.start + self.pcm.len()
    }
}

/// Divide el audio en vivo en trozos de 4 a 25 s, en las pausas.
///
/// No borra lo dudoso: solo descarta el silencio total. Con música de fondo no hay
/// pausas claras, y entonces corta en el punto más bajo.
pub struct Cutter {
    start: usize,
    pcm: Vec<f32>,
    levels: Vec<f32>,
    recent: VecDeque<f32>,
}

impl Default for Cutter {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Cutter {
    pub fn new(start: usize) -> Self {
        Self {
            start,
            pcm: Vec::new(),
            levels: Vec::new(),
            recent: VecDeque::new(),
        }
    }

    pub fn push(&mut self, pcm: &[f32]) -> Vec<Cut> {
        self.pcm.extend_from_slice(pcm);
        let mut out = Vec::new();
        while (self.levels.len() + 1) * FRAME <= self.pcm.len() {
            let at = self.levels.len() * FRAME;
            let level = rms(&self.pcm[at..at + FRAME]);
            self.levels.push(level);
            self.recent.push_back(level);
            if self.recent.len() > 10 * 50 {
                self.recent.pop_front();
            }
            // Evaluar cada 100 ms basta y mantiene bajo el uso de CPU.
            if self.levels.len().is_multiple_of(5) {
                if let Some(frames) = self.cut_point() {
                    out.extend(self.take(frames * FRAME));
                } else if self.levels.len() >= 100 && self.levels.iter().all(|l| *l < SILENCE) {
                    // Dos segundos de silencio total: se sueltan, salvo el final.
                    self.drop_front((self.levels.len() - 15) * FRAME);
                }
            }
        }
        out
    }

    /// Entrega lo que quede al terminar.
    pub fn finish(&mut self) -> Option<Cut> {
        self.take(self.pcm.len())
    }

    fn cut_point(&self) -> Option<usize> {
        let n = self.levels.len();
        let mut sorted: Vec<f32> = self.recent.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let floor = sorted[sorted.len() / 10];
        let loud = sorted[sorted.len() * 9 / 10];
        // Pausa: cerca del fondo y bastante más bajo que la voz.
        let limit = (floor * 2.0).max(SILENCE).min((loud * 0.25).max(SILENCE));
        let quiet = self.levels.iter().rev().take_while(|l| **l <= limit).count();
        let spoken = n - quiet;
        let pause = match spoken {
            0 => return None,
            s if s < MIN => 75,     // frase corta: 1,5 s
            s if s < COMFORT => 25, // 0,5 s
            _ => 10,                // 0,2 s
        };
        if quiet >= pause {
            return Some(spoken + quiet / 2);
        }
        if n < MAX {
            return None;
        }
        // Sin pausas: el medio segundo más bajo de los últimos ocho.
        let from = n - 8 * 50;
        let best = (from..n - 25).min_by(|&a, &b| {
            let sum = |i: usize| self.levels[i..i + 25].iter().sum::<f32>();
            sum(a).total_cmp(&sum(b))
        })?;
        Some(best + 12)
    }

    fn take(&mut self, samples: usize) -> Option<Cut> {
        let start = self.start;
        let silent = self.levels.iter().take(samples.div_ceil(FRAME)).all(|l| *l < SILENCE);
        let rest = self.pcm.split_off(samples);
        let pcm = std::mem::replace(&mut self.pcm, rest);
        self.levels.drain(..(samples / FRAME).min(self.levels.len()));
        self.start += samples;
        (!silent && !pcm.is_empty()).then_some(Cut { start, pcm })
    }

    fn drop_front(&mut self, samples: usize) {
        self.pcm.drain(..samples);
        self.levels.drain(..samples / FRAME);
        self.start += samples;
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn tone(seconds: f32, level: f32) -> Vec<f32> {
        (0..(seconds * SAMPLE_RATE as f32) as usize).map(|i| level * (i as f32 * 0.17).sin()).collect()
    }
    fn seconds(c: &Cut) -> f32 {
        c.pcm.len() as f32 / SAMPLE_RATE as f32
    }
    fn run(pcm: &[f32], block: usize) -> Vec<Cut> {
        let mut c = Cutter::default();
        let mut out: Vec<Cut> = pcm.chunks(block).flat_map(|b| c.push(b)).collect();
        out.extend(c.finish());
        out
    }

    #[test]
    fn corta_en_la_pausa() {
        let pcm = [tone(5.0, 0.2), tone(0.8, 0.0), tone(5.0, 0.2)].concat();
        let cuts = run(&pcm, 1600);
        assert_eq!(cuts.len(), 2);
        assert!((5.0..5.9).contains(&seconds(&cuts[0])), "{}", seconds(&cuts[0]));
    }

    #[test]
    fn no_corta_frases_cortas_en_pausas_breves() {
        let pcm = [tone(1.0, 0.2), tone(0.6, 0.0), tone(1.5, 0.2)].concat();
        assert_eq!(run(&pcm, 1600).len(), 1);
    }

    #[test]
    fn sin_pausas_respeta_el_maximo() {
        let cuts = run(&tone(70.0, 0.2), 1600);
        assert!(cuts.len() >= 3);
        assert!(cuts.iter().all(|c| seconds(c) <= 25.2));
    }

    #[test]
    fn el_silencio_total_no_se_transcribe_y_el_tiempo_no_se_mueve() {
        let pcm = [tone(60.0, 0.0), tone(3.0, 0.2)].concat();
        let cuts = run(&pcm, 1600);
        assert_eq!(cuts.len(), 1);
        assert!((59.0..=60.0).contains(&(cuts[0].start as f32 / SAMPLE_RATE as f32)));
        assert_eq!(cuts[0].end(), pcm.len());
    }

    #[test]
    fn un_ruido_bajo_se_conserva() {
        assert_eq!(run(&tone(3.0, 0.004), 1600).len(), 1);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(40))]
        #[test]
        fn los_trozos_van_en_orden_y_son_fieles(parts in prop::collection::vec((0.1f32..9.0, prop::bool::ANY), 1..8), block in 100usize..5000) {
            let pcm: Vec<f32> = parts.iter().flat_map(|&(s, loud)| tone(s, if loud { 0.2 } else { 0.0 })).collect();
            let mut end = 0;
            let mut kept = 0.0f64;
            for c in run(&pcm, block) {
                prop_assert!(c.start >= end);
                prop_assert_eq!(&c.pcm[..], &pcm[c.start..c.end()]);
                end = c.end();
                kept += c.pcm.iter().map(|v| (v * v) as f64).sum::<f64>();
            }
            let all: f64 = pcm.iter().map(|v| (v * v) as f64).sum();
            prop_assert!((all - kept).abs() <= all * 0.001 + 0.01, "se perdió sonido: {} de {}", all - kept, all);
        }
    }
}
