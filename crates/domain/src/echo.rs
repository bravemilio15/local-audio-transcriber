use crate::Segment;

/// El micrófono repite lo que sale por los parlantes: misma frase, casi al mismo tiempo.
pub fn is_echo(mic: &Segment, main: &[Segment]) -> bool {
    let said = tokens(&mic.text);
    if said.len() < 3 {
        return false; // "sí", "ya", "claro": las dos personas pueden decirlo
    }
    let heard: Vec<String> = main
        .iter()
        .filter(|s| s.sound.is_none() && s.start_ms <= mic.end_ms + 1500 && mic.start_ms <= s.end_ms + 1500)
        .flat_map(|s| tokens(&s.text))
        .collect();
    let common = longest_common(&said, &heard);
    common * 10 >= said.len() * 7
}

fn tokens(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Palabras en el mismo orden en ambas listas.
fn longest_common(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { diagonal + 1 } else { above.max(row[j]) };
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Track;

    fn s(track: Track, start_ms: u64, text: &str) -> Segment {
        Segment {
            id: 0,
            track,
            start_ms,
            end_ms: start_ms + 2000,
            speaker: None,
            sound: None,
            text: text.into(),
            words: vec![],
        }
    }

    #[test]
    fn detecta_la_frase_repetida() {
        let main = [s(Track::Main, 1000, "Mañana nos vemos a las ocho.")];
        assert!(is_echo(&s(Track::Mic, 1200, "mañana nos vemos las ocho"), &main));
    }

    #[test]
    fn respeta_lo_que_uno_dice() {
        let main = [s(Track::Main, 1000, "Mañana nos vemos a las ocho.")];
        assert!(!is_echo(&s(Track::Mic, 1200, "no puedo tengo clase a esa hora"), &main));
        assert!(
            !is_echo(&s(Track::Mic, 90_000, "Mañana nos vemos a las ocho."), &main),
            "dicho mucho después no es eco"
        );
        assert!(!is_echo(&s(Track::Mic, 1200, "a las ocho"), &[s(Track::Main, 1000, "sí")]));
    }

    #[test]
    fn no_borra_respuestas_cortas() {
        assert!(!is_echo(&s(Track::Mic, 0, "Sí, claro"), &[s(Track::Main, 0, "Sí, claro")]));
    }
}
