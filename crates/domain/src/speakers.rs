use std::collections::BTreeMap;

use crate::Word;

/// Una persona que habla menos que esto en toda la sesión suele ser un error del modelo.
const GHOST_MS: u64 = 1500;
/// Pausa que separa dos tramos aunque no haya puntuación.
const CLAUSE_PAUSE_MS: u64 = 600;
/// Palabras seguidas que bastan para creer que de verdad habló otra persona.
const REAL_TURN_WORDS: usize = 5;
/// Distancia máxima para dar una palabra suelta al turno más cercano.
const NEAR_MS: u64 = 1500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker: u8,
}

/// Da a cada palabra la persona que hablaba en ese momento, numeradas por orden de aparición.
pub fn assign_speakers(words: Vec<Word>, turns: &[Turn]) -> Vec<(Word, Option<u8>)> {
    let mut total: BTreeMap<u8, u64> = BTreeMap::new();
    for t in turns {
        *total.entry(t.speaker).or_default() += t.end_ms.saturating_sub(t.start_ms);
    }
    let real = |s: u8| total.len() == 1 || total[&s] >= GHOST_MS;
    let mut turns: Vec<&Turn> = turns.iter().filter(|t| real(t.speaker)).collect();
    turns.sort_by_key(|t| t.start_ms);
    let longest = turns.iter().map(|t| t.end_ms - t.start_ms.min(t.end_ms)).max().unwrap_or(0);

    let mut who: Vec<Option<u8>> = Vec::with_capacity(words.len());
    for w in &words {
        // Solo se miran los turnos que pueden tocar la palabra: con horas de audio hay miles.
        let from = turns.partition_point(|t| t.start_ms + longest + NEAR_MS < w.start_ms);
        let to = turns.partition_point(|t| t.start_ms <= w.end_ms + NEAR_MS);
        let near = turns[from.min(to)..to].iter();
        let best = near
            .map(|t| {
                let overlap = w.end_ms.min(t.end_ms).saturating_sub(w.start_ms.max(t.start_ms));
                let gap = t.start_ms.saturating_sub(w.end_ms).max(w.start_ms.saturating_sub(t.end_ms));
                (t.speaker, overlap, gap)
            })
            .filter(|&(_, _, gap)| gap <= NEAR_MS)
            .max_by_key(|&(_, overlap, gap)| (overlap, u64::MAX - gap));
        who.push(best.map(|b| b.0).or(who.last().copied().flatten()));
    }

    // Una palabra suelta en medio de otra persona casi siempre es un borde mal puesto.
    for i in 1..who.len().saturating_sub(1) {
        let short = words[i].end_ms.saturating_sub(words[i].start_ms) < 400;
        let alone = words[i].start_ms.saturating_sub(words[i - 1].end_ms) < 300 && words[i + 1].start_ms.saturating_sub(words[i].end_ms) < 300;
        if short && alone && who[i] != who[i - 1] && who[i - 1] == who[i + 1] {
            who[i] = who[i - 1];
        }
    }

    settle_clauses(&words, &mut who);

    let mut order: BTreeMap<u8, u8> = BTreeMap::new();
    words
        .into_iter()
        .zip(who)
        .map(|(w, s)| {
            let next = order.len() as u8 + 1;
            (w, s.map(|s| *order.entry(s).or_insert(next)))
        })
        .collect()
}

/// Evita que una frase quede partida entre dos personas.
///
/// El modelo ubica los cambios con un margen de medio segundo, y al hablar rápido eso cae a
/// mitad de frase. Cada tramo entre signos de puntuación o pausas pasa a quien más habló en él.
fn settle_clauses(words: &[Word], who: &mut [Option<u8>]) {
    let mut start = 0;
    for i in 0..words.len() {
        let ends = words[i].text.trim_end().ends_with(['.', ',', ';', ':', '?', '!', '\u{2026}']);
        let pause = words.get(i + 1).is_none_or(|n| n.start_ms.saturating_sub(words[i].end_ms) > CLAUSE_PAUSE_MS);
        if !ends && !pause {
            continue;
        }
        let clause = start..i + 1;
        start = i + 1;
        let mut time: BTreeMap<Option<u8>, u64> = BTreeMap::new();
        for k in clause.clone() {
            *time.entry(who[k]).or_default() += words[k].end_ms.saturating_sub(words[k].start_ms).max(1);
        }
        // Si las dos partes son largas, faltó un signo entre dos personas de verdad.
        let runs = who[clause.clone()].chunk_by(|a, b| a == b);
        if time.len() < 2 || runs.clone().all(|r| r.len() >= REAL_TURN_WORDS) {
            continue;
        }
        let best = time.into_iter().max_by_key(|t| t.1).and_then(|t| t.0);
        who[clause].fill(best);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn w(start_ms: u64, end_ms: u64) -> Word {
        Word {
            start_ms,
            end_ms,
            text: "x".into(),
        }
    }
    fn t(start_ms: u64, end_ms: u64, speaker: u8) -> Turn {
        Turn { start_ms, end_ms, speaker }
    }
    fn who(words: Vec<Word>, turns: &[Turn]) -> Vec<Option<u8>> {
        assign_speakers(words, turns).into_iter().map(|x| x.1).collect()
    }

    #[test]
    fn numera_por_orden_de_aparicion() {
        assert_eq!(who(vec![w(0, 500), w(3000, 3500)], &[t(0, 2000, 7), t(2500, 5000, 3)]), [Some(1), Some(2)]);
    }

    #[test]
    fn gana_quien_mas_se_solapa() {
        assert_eq!(who(vec![w(100, 200), w(1900, 2600)], &[t(0, 2000, 1), t(2000, 5000, 2)]), [Some(1), Some(2)]);
    }

    #[test]
    fn descarta_a_quien_casi_no_habla() {
        // Como en la charla de prueba: una "persona" con un segundo en veinte minutos.
        assert_eq!(
            who(
                vec![w(0, 500), w(5000, 5400), w(6000, 6500)],
                &[t(0, 4900, 1), t(5000, 5900, 2), t(6000, 9000, 1)]
            ),
            [Some(1); 3]
        );
    }

    #[test]
    fn una_sola_persona_breve_se_conserva() {
        assert_eq!(who(vec![w(0, 500)], &[t(0, 600, 4)]), [Some(1)]);
    }

    #[test]
    fn corrige_una_palabra_suelta() {
        let turns = [t(0, 1000, 1), t(1000, 1200, 2), t(1200, 4000, 1), t(5000, 9000, 2)];
        assert_eq!(
            who(vec![w(800, 990), w(1010, 1190), w(1210, 1500), w(6000, 6200)], &turns),
            [Some(1), Some(1), Some(1), Some(2)]
        );
    }

    fn say(text: &str) -> Vec<Word> {
        text.split(' ')
            .enumerate()
            .map(|(i, t)| Word {
                start_ms: i as u64 * 300,
                end_ms: i as u64 * 300 + 280,
                text: t.into(),
            })
            .collect()
    }

    #[test]
    fn no_parte_una_frase_entre_dos_personas() {
        // De una prueba real: "¿Cuál es el traje en mi" / "oferta?"
        let words = say("¿Cuál es el traje en mi oferta? ¿Puede romper?");
        assert_eq!(
            who(words, &[t(0, 1750, 1), t(1750, 9000, 2)]),
            [[Some(1); 7].as_slice(), &[Some(2); 2]].concat()
        );
    }

    #[test]
    fn respeta_el_cambio_en_una_coma() {
        let words = say("Póntela, quítatela, atrás demonio atrás.");
        assert_eq!(
            who(
                words,
                &[t(0, 290, 1), t(300, 580, 2), t(600, 9000, 3), t(10_000, 12_000, 1), t(12_000, 14_000, 2)]
            ),
            [Some(1), Some(2), Some(3), Some(3), Some(3)]
        );
    }

    #[test]
    fn si_falta_el_signo_dos_turnos_largos_se_separan() {
        let words = say("a qué hora llegas hoy pues creo que a las ocho");
        assert_eq!(
            who(words, &[t(0, 1490, 1), t(1490, 9000, 2), t(10_000, 12_000, 1)]),
            [[Some(1); 5].as_slice(), &[Some(2); 6]].concat()
        );
    }

    #[test]
    fn sin_turnos_no_inventa_personas() {
        assert_eq!(who(vec![w(0, 100)], &[]), [None]);
    }

    proptest! {
        #[test]
        fn conserva_todas_las_palabras(
            ws in prop::collection::vec((0u64..100_000, 1u64..900), 0..60),
            ts in prop::collection::vec((0u64..100_000, 1u64..9000, 1u8..9), 0..30),
        ) {
            let mut words: Vec<_> = ws.iter().map(|&(s, d)| w(s, s + d)).collect();
            words.sort_by_key(|w| w.start_ms);
            let turns: Vec<_> = ts.iter().map(|&(s, d, p)| t(s, s + d, p)).collect();
            let out = assign_speakers(words.clone(), &turns);
            prop_assert_eq!(out.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), words);
            prop_assert!(out.iter().all(|x| x.1.is_none_or(|s| (1..=8).contains(&s))));
        }
    }
}
