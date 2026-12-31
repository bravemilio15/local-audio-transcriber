use domain::SAMPLE_RATE;

/// Mantiene una pista en vivo al ritmo del reloj.
///
/// Windows no entrega nada mientras la app está callada. Sin esto, los tiempos
/// quedarían corridos y las dos pistas dejarían de coincidir.
#[derive(Default)]
pub(crate) struct Timeline {
    pub samples: usize,
}

/// Retraso normal del sistema: no se rellena antes.
const SLACK: usize = SAMPLE_RATE / 2;

impl Timeline {
    /// Silencio que hay que añadir antes de `incoming` muestras, según el tiempo grabado.
    pub fn gap(&self, elapsed_ms: u64, incoming: usize) -> usize {
        let expected = domain::ms_to_samples(elapsed_ms);
        let missing = expected.saturating_sub(self.samples + incoming);
        if missing > SLACK {
            missing - if incoming == 0 { SLACK / 2 } else { 0 }
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rellena_el_silencio_de_la_app() {
        let mut t = Timeline::default();
        assert_eq!(t.gap(300, 0), 0, "un retraso breve es normal");
        t.samples += t.gap(10_000, 0);
        assert!((9.5..=10.0).contains(&(t.samples as f32 / 16_000.0)));
        let g = t.gap(20_000, 1600);
        assert_eq!(t.samples + g + 1600, 320_000);
    }

    #[test]
    fn con_audio_continuo_no_agrega_nada() {
        let mut t = Timeline::default();
        for i in 1..1000 {
            assert_eq!(t.gap(i * 10, 160), 0);
            t.samples += 160;
        }
    }
}
