use serde::{Deserialize, Serialize};

use crate::Quality;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Cuándo se ve la bolita sobre las demás ventanas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ball {
    Always,
    Recording,
    #[default]
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub quality: Quality,
    pub speakers: bool,
    pub sounds: bool,
    pub keep_audio: bool,
    /// Días que se conserva el audio. 0 significa siempre.
    pub audio_days: u32,
    pub mic: bool,
    pub mic_id: Option<String>,
    pub background: bool,
    /// Apagada hasta que la persona la pida o acepte la sugerencia.
    pub ball: Ball,
    /// Ya respondió a la sugerencia de usarla.
    pub ball_offered: bool,
    /// No sale en capturas ni al compartir pantalla.
    pub ball_private: bool,
    pub autostart: bool,
    /// Ya leyó el recordatorio de pedir permiso a las demás personas.
    pub consent: bool,
    /// Ya guardó o descartó el código de recuperación.
    pub recovery_shown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            quality: Quality::Auto,
            speakers: true,
            sounds: true,
            keep_audio: true,
            audio_days: 30,
            mic: false,
            mic_id: None,
            background: true,
            ball: Ball::Off,
            ball_offered: false,
            ball_private: false,
            autostart: false,
            consent: false,
            recovery_shown: false,
        }
    }
}
