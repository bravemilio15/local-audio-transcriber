use std::f32::consts::PI;

const RATIO: usize = 3;
const TAPS: usize = 96;

/// De 48 kHz estéreo intercalado, lo que entrega Windows, a 16 kHz mono.
pub struct Decimator {
    filter: Vec<f32>,
    history: Vec<f32>,
}

impl Default for Decimator {
    fn default() -> Self {
        // Filtro que quita lo que no cabe en 16 kHz; sin él aparecerían silbidos falsos.
        let cutoff = 7400.0 / 48_000.0;
        let middle = (TAPS - 1) as f32 / 2.0;
        let mut filter: Vec<f32> = (0..TAPS)
            .map(|i| {
                let x = i as f32 - middle;
                let sinc = (2.0 * PI * cutoff * x).sin() / (PI * x);
                let window = 0.42 - 0.5 * (2.0 * PI * i as f32 / (TAPS - 1) as f32).cos() + 0.08 * (4.0 * PI * i as f32 / (TAPS - 1) as f32).cos();
                sinc * window
            })
            .collect();
        let sum: f32 = filter.iter().sum();
        filter.iter_mut().for_each(|v| *v /= sum);
        Self {
            filter,
            history: vec![0.0; TAPS - 1],
        }
    }
}

impl Decimator {
    pub fn push(&mut self, stereo: &[f32]) -> Vec<f32> {
        // Promedio de los canales: sumarlos saturaría.
        self.history.extend(stereo.as_chunks::<2>().0.iter().map(|c| (c[0] + c[1]) / 2.0));
        let mut out = Vec::with_capacity(stereo.len() / 2 / RATIO + 1);
        let mut at = 0;
        while at + TAPS <= self.history.len() {
            out.push(self.history[at..at + TAPS].iter().zip(&self.filter).map(|(a, b)| a * b).sum());
            at += RATIO;
        }
        self.history.drain(..at.min(self.history.len()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hz: f32, block: usize) -> Vec<f32> {
        let stereo: Vec<f32> = (0..96_000).flat_map(|i| [0.5 * (2.0 * PI * hz * i as f32 / 48_000.0).sin(); 2]).collect();
        let mut d = Decimator::default();
        stereo.chunks(block * 2).flat_map(|b| d.push(b)).collect()
    }
    fn peak(x: &[f32]) -> f32 {
        x[1000..].iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    #[test]
    fn conserva_la_voz_y_quita_lo_agudo() {
        for hz in [100.0, 1000.0, 5000.0] {
            assert!((peak(&run(hz, 480)) - 0.5).abs() < 0.02, "{hz}");
        }
        assert!(peak(&run(12_000.0, 480)) < 0.003);
    }

    #[test]
    fn el_tamano_de_los_bloques_no_cambia_nada() {
        let a = run(440.0, 480);
        assert!((31_990..=32_000).contains(&a.len()));
        assert_eq!(a, run(440.0, 7));
    }
}
