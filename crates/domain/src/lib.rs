//! Reglas de la app. No conoce Windows, Tauri, la base de datos ni los modelos.

mod cutter;
mod decimate;
mod echo;
mod export;
mod session;
mod speakers;
mod transcript;

pub use cutter::{Cut, Cutter};
pub use decimate::Decimator;
pub use echo::is_echo;
pub use export::{to_srt, to_txt};
pub use session::{Event, Session, State};
pub use speakers::{Turn, assign_speakers};
pub use transcript::{Segment, SoundEvent, Track, Word, merge_sounds, split_sentences};

/// Todo el audio interno es mono a esta frecuencia.
pub const SAMPLE_RATE: usize = 16_000;

pub fn ms_to_samples(ms: u64) -> usize {
    (ms as usize) * SAMPLE_RATE / 1000
}

pub fn samples_to_ms(samples: usize) -> u64 {
    (samples as u64) * 1000 / SAMPLE_RATE as u64
}
