use std::fmt::Write;

use crate::Segment;

/// Tiempo en pantalla de una marca de sonido.
const SOUND_MS: u64 = 2500;

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn stamp(ms: u64) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Texto por párrafos: las frases seguidas de una misma persona van juntas.
pub fn to_txt(title: &str, segments: &[Segment], name: impl Fn(&Segment) -> Option<String>) -> String {
    let mut out = format!("{title}\n");
    let mut previous: Option<(Option<String>, u64)> = None;
    for s in segments {
        if let Some(sound) = &s.sound {
            let _ = write!(out, "\n\n[{}] [{}]", clock(s.start_ms), sound);
            previous = None;
            continue;
        }
        let who = name(s);
        let same = previous.as_ref().is_some_and(|(p, end)| *p == who && s.start_ms.saturating_sub(*end) < 4000);
        if same {
            let _ = write!(out, " {}", s.text);
        } else {
            let label = who.as_ref().map(|w| format!("{w}: ")).unwrap_or_default();
            let _ = write!(out, "\n\n[{}] {label}{}", clock(s.start_ms), s.text);
        }
        previous = Some((who, s.end_ms));
    }
    out.push('\n');
    out
}

/// Subtítulos. Cada línea dura al menos un segundo para que se alcance a leer.
pub fn to_srt(segments: &[Segment], name: impl Fn(&Segment) -> Option<String>) -> String {
    let mut out = String::new();
    for (i, s) in segments.iter().enumerate() {
        let next = segments.get(i + 1).map_or(u64::MAX, |n| n.start_ms);
        // Una música de una hora no debe tapar los subtítulos.
        let shown = if s.sound.is_some() { s.end_ms.min(s.start_ms + SOUND_MS) } else { s.end_ms };
        let end = shown.max((s.start_ms + 1000).min(next)).max(s.start_ms + 1);
        let text = match &s.sound {
            Some(sound) => format!("[{sound}]"),
            None => name(s).map(|w| format!("{w}: ")).unwrap_or_default() + &s.text,
        };
        let _ = write!(out, "{}\n{} --> {}\n{}\n\n", i + 1, stamp(s.start_ms), stamp(end), text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Track;

    fn s(start_ms: u64, end_ms: u64, speaker: u8, text: &str) -> Segment {
        Segment {
            id: 0,
            track: Track::Main,
            start_ms,
            end_ms,
            speaker: Some(speaker),
            sound: None,
            text: text.into(),
            words: vec![],
        }
    }
    fn sample() -> Vec<Segment> {
        let mut music = s(9000, 12_000, 1, "");
        music.sound = Some("Música".into());
        vec![
            s(0, 1500, 1, "Hola."),
            s(1600, 3000, 1, "¿Cómo estás?"),
            s(3100, 3300, 2, "Bien."),
            music,
            s(3_723_004, 3_724_000, 1, "Listo."),
        ]
    }
    fn who(s: &Segment) -> Option<String> {
        s.speaker.map(|n| if n == 1 { "Ana".into() } else { format!("Persona {n}") })
    }

    #[test]
    fn txt() {
        assert_eq!(
            to_txt("Prueba", &sample(), who),
            "Prueba\n\n\n[0:00] Ana: Hola. ¿Cómo estás?\n\n[0:03] Persona 2: Bien.\n\n[0:09] [Música]\n\n[1:02:03] Ana: Listo.\n"
        );
    }

    #[test]
    fn srt() {
        let out = to_srt(&sample(), who);
        assert!(out.starts_with("1\n00:00:00,000 --> 00:00:01,500\nAna: Hola.\n\n2\n"));
        assert!(out.contains("3\n00:00:03,100 --> 00:00:04,100\nPersona 2: Bien.\n"), "{out}");
        assert!(out.contains("00:00:09,000 --> 00:00:11,500\n[Música]") && out.contains("01:02:03,004 --> 01:02:04,004"));
    }
}
