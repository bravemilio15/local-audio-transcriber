//! Casos de uso y puertos. Los adaptadores implementan `ports`; la app elige cuáles usar.

mod models;
mod pipeline;
pub mod ports;
mod runner;
mod settings;
mod sounds;
#[cfg(test)]
mod tests;
mod timeline;

pub use models::{ModelChoice, Quality, pick_model, prepare};
pub use pipeline::post_process;
pub use ports::*;
pub use runner::{Controls, Deps, Notice, Progress, RunOptions, SharedControls, Step, recover, run};
pub use settings::{Ball, Settings, Theme};
pub use sounds::sound_name;

/// Título inicial de una sesión en vivo o el nombre del archivo sin extensión.
pub fn title_from_file(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 5 => stem.to_string(),
        _ => base.to_string(),
    }
}
