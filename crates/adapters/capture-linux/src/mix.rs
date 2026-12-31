//! Una app puede sonar por varias salidas a la vez, como dos pestañas: aquí se juntan en una.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Sin datos por este tiempo, una salida ya no hace esperar a las demás.
const STALE: Duration = Duration::from_millis(150);
/// Un segundo guardado sin salir significa que otra salida se atrasó: no se espera más.
const FULL: usize = 16_000;

#[derive(Default)]
pub struct Voice {
    waiting: VecDeque<f32>,
    last: Option<Instant>,
}


impl Voice {
    pub fn push(&mut self, pcm: impl IntoIterator<Item = f32>, now: Instant) {
        self.waiting.extend(pcm);
        self.last = Some(now);
    }
}

/// Suma lo que ya llegó de todas las salidas.
pub fn mix<'a>(voices: impl Iterator<Item = &'a mut Voice>, now: Instant) -> Vec<f32> {
    let mut voices: Vec<&mut Voice> = voices.collect();
    let longest = voices.iter().map(|v| v.waiting.len()).max().unwrap_or(0);
    let fresh = voices.iter().filter(|v| v.last.is_some_and(|t| now.duration_since(t) < STALE));
    let ready = match fresh.map(|v| v.waiting.len()).min() {
        Some(n) if longest < FULL => n,
        _ => longest,
    };
    let mut out = vec![0.0; ready];
    for v in &mut voices {
        let n = ready.min(v.waiting.len());
        for (o, s) in out.iter_mut().zip(v.waiting.drain(..n)) {
            *o += s;
        }
    }
    for o in &mut out {
        *o = o.clamp(-1.0, 1.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suma_y_espera_a_la_mas_atrasada() {
        let now = Instant::now();
        let (mut a, mut b) = (Voice::default(), Voice::default());
        a.push([0.5; 4], now);
        b.push([0.25; 2], now);
        assert_eq!(mix([&mut a, &mut b].into_iter(), now), [0.75, 0.75]);
        assert_eq!(mix([&mut a, &mut b].into_iter(), now), [0.0; 0]);
        // La otra se detuvo: lo que quedaba sale igual.
        a.push([0.5; 1], now + STALE);
        assert_eq!(mix([&mut a, &mut b].into_iter(), now + STALE), [0.5; 3]);
    }

    #[test]
    fn no_acumula_sin_limite_ni_se_pasa_de_volumen() {
        let now = Instant::now();
        let (mut a, mut b) = (Voice::default(), Voice::default());
        a.push(vec![0.9; FULL], now);
        b.push([0.9], now);
        let out = mix([&mut a, &mut b].into_iter(), now);
        assert_eq!((out.len(), out[0], out[1]), (FULL, 1.0, 0.9));
    }

    #[test]
    fn sin_salidas_no_hay_nada() {
        assert!(mix(std::iter::empty(), Instant::now()).is_empty());
    }
}
