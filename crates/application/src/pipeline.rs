use domain::{Segment, SoundEvent, Track, Word, assign_speakers, is_echo, merge_sounds, split_sentences};

use crate::{ports::*, runner::Step, sounds};

/// Tramo que se lee del disco cada vez: la RAM no crece con la duración.
const PIECE_MS: u64 = 60_000;

/// Últimos pasos, con el audio ya completo: personas, sonidos y frases repetidas por eco.
pub fn post_process(
    engine: &mut dyn TranscriptionEngine,
    audio: &dyn AudioStore,
    session: i64,
    segments: Vec<Segment>,
    speakers: bool,
    sounds: bool,
    step: &mut dyn FnMut(Step) -> bool,
) -> Result<Vec<Segment>> {
    let (mut main, mic): (Vec<_>, Vec<_>) = segments.into_iter().filter(|s| s.sound.is_none()).partition(|s| s.track == Track::Main);
    let total = audio.duration_ms(session, Track::Main)?;

    if speakers && !main.is_empty() && step(Step::Speakers) {
        engine.diarize_start()?;
        for from in (0..total).step_by(PIECE_MS as usize) {
            engine.diarize_feed(&audio.read(session, Track::Main, from, PIECE_MS)?)?;
        }
        let turns = engine.diarize_finish()?;
        let words: Vec<Word> = main.iter_mut().flat_map(|s| std::mem::take(&mut s.words)).collect();
        if !words.is_empty() {
            main = split_sentences(Track::Main, assign_speakers(words, &turns));
        }
    }

    let mic: Vec<Segment> = mic.into_iter().filter(|m| !is_echo(m, &main)).collect();
    let mut all = main;
    all.extend(mic);

    if sounds && step(Step::Sounds) {
        let mut events = Vec::new();
        for from in (0..total).step_by(sounds::WINDOW_MS as usize) {
            let pcm = audio.read(session, Track::Main, from, sounds::WINDOW_MS)?;
            // Menos de un segundo, o silencio: no hay nada que reconocer.
            if pcm.len() < domain::SAMPLE_RATE || pcm.iter().all(|v| v.abs() < 0.002) {
                continue;
            }
            let end = from + domain::samples_to_ms(pcm.len());
            let mut names: Vec<_> = engine.tag_sounds(&pcm)?.iter().filter_map(|(l, p)| sounds::sound_name(l, *p)).collect();
            names.sort_unstable();
            names.dedup();
            events.extend(names.into_iter().map(|n| SoundEvent {
                start_ms: from,
                end_ms: end,
                name: n.into(),
            }));
        }
        all.extend(merge_sounds(events, sounds::GAP_MS));
    }
    // Un sonido se anuncia antes de la frase que empieza con él.
    all.sort_by_key(|s| (s.start_ms, s.sound.is_none(), s.end_ms));
    Ok(all)
}
