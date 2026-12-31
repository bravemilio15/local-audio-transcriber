use serde::{Deserialize, Serialize};

const PAUSE_MS: u64 = 1000;
const MAX_CHARS: usize = 240;

/// De dónde viene el sonido. El micrófono va siempre aparte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Main,
    Mic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Una línea de la transcripción: una frase, o un sonido si `sound` tiene valor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub id: i64,
    pub track: Track,
    pub start_ms: u64,
    pub end_ms: u64,
    /// 1 a 8. `None` mientras no se separan las personas, y siempre en el micrófono.
    pub speaker: Option<u8>,
    pub sound: Option<String>,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub words: Vec<Word>,
}

impl Segment {
    pub fn speech(track: Track, speaker: Option<u8>, words: Vec<Word>) -> Option<Self> {
        let (first, last) = (words.first()?, words.last()?);
        Some(Self {
            id: 0,
            track,
            start_ms: first.start_ms,
            end_ms: last.end_ms.max(first.start_ms),
            speaker,
            sound: None,
            text: words.iter().map(|w| w.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "),
            words,
        })
    }
}

/// Une palabras en frases: corta en el punto final, en una pausa larga o al cambiar de persona.
pub fn split_sentences(track: Track, words: Vec<(Word, Option<u8>)>) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut current: Vec<Word> = Vec::new();
    let mut speaker = None;
    let mut chars = 0;
    for (word, who) in words {
        if let Some(prev) = current.last() {
            let long = chars > MAX_CHARS && prev.text.ends_with([',', ';', ':']);
            let ends = prev.text.trim_end().ends_with(['.', '?', '!', '\u{2026}']);
            if ends || long || who != speaker || word.start_ms.saturating_sub(prev.end_ms) > PAUSE_MS {
                out.extend(Segment::speech(track, speaker, std::mem::take(&mut current)));
                chars = 0;
            }
        }
        speaker = who;
        chars += word.text.len() + 1;
        current.push(word);
    }
    out.extend(Segment::speech(track, speaker, current));
    out.retain(|s| !s.text.is_empty());
    out
}

/// Un sonido reconocido en una ventana de audio, ya con su nombre en español.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundEvent {
    pub start_ms: u64,
    pub end_ms: u64,
    pub name: String,
}

/// Une ventanas seguidas con el mismo sonido en una sola marca.
pub fn merge_sounds(mut events: Vec<SoundEvent>, gap_ms: u64) -> Vec<Segment> {
    events.sort_by(|a, b| (&a.name, a.start_ms).cmp(&(&b.name, b.start_ms)));
    let mut merged: Vec<SoundEvent> = Vec::new();
    for e in events {
        match merged.last_mut() {
            Some(m) if m.name == e.name && e.start_ms <= m.end_ms + gap_ms => m.end_ms = m.end_ms.max(e.end_ms),
            _ => merged.push(e),
        }
    }
    merged.sort_by_key(|e| e.start_ms);
    merged
        .into_iter()
        .map(|e| Segment {
            id: 0,
            track: Track::Main,
            start_ms: e.start_ms,
            end_ms: e.end_ms,
            speaker: None,
            text: String::new(),
            sound: Some(e.name),
            words: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, start_ms: u64, end_ms: u64) -> (Word, Option<u8>) {
        (
            Word {
                start_ms,
                end_ms,
                text: text.into(),
            },
            None,
        )
    }

    fn texts(s: &[Segment]) -> Vec<&str> {
        s.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn corta_en_punto_y_en_pausa() {
        let s = split_sentences(
            Track::Main,
            vec![
                w("Hola", 0, 300),
                w("a", 320, 400),
                w("todos.", 410, 900),
                w("Vamos", 1000, 1300),
                w("ya", 65_000, 65_200),
            ],
        );
        assert_eq!(texts(&s), ["Hola a todos.", "Vamos", "ya"]);
        assert_eq!((s[0].start_ms, s[0].end_ms), (0, 900));
    }

    #[test]
    fn corta_al_cambiar_de_persona() {
        let mut words = vec![w("Sí", 0, 200), w("claro", 250, 500), w("no", 520, 700)];
        words[0].1 = Some(1);
        words[1].1 = Some(1);
        words[2].1 = Some(2);
        let s = split_sentences(Track::Main, words);
        assert_eq!(texts(&s), ["Sí claro", "no"]);
        assert_eq!((s[0].speaker, s[1].speaker), (Some(1), Some(2)));
    }

    #[test]
    fn sin_palabras_no_hay_frases() {
        assert!(split_sentences(Track::Mic, vec![]).is_empty());
        assert!(split_sentences(Track::Mic, vec![w(" ", 0, 10)]).is_empty());
    }

    #[test]
    fn une_sonidos_seguidos() {
        let e = |s, e, n: &str| SoundEvent {
            start_ms: s,
            end_ms: e,
            name: n.into(),
        };
        let s = merge_sounds(vec![e(0, 10, "Música"), e(5, 9, "Risas"), e(10, 20, "Música"), e(90, 99, "Música")], 5);
        let got: Vec<_> = s.iter().map(|s| (s.sound.as_deref().unwrap(), s.start_ms, s.end_ms)).collect();
        assert_eq!(got, [("Música", 0, 20), ("Risas", 5, 9), ("Música", 90, 99)]);
    }
}
