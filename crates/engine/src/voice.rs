use protocol::{Device, Word};
use transcribe_cpp::{DeviceType, Model, RunOptions, Session, TimestampKind};

use crate::Result;

/// El modelo rechaza audios de menos de 20 ms y falla más con los muy cortos.
const MIN_SAMPLES: usize = 16_000;

pub struct Voice {
    pub path: String,
    session: Session,
}

pub fn devices() -> Vec<Device> {
    transcribe_cpp::devices()
        .into_iter()
        .map(|d| Device {
            discrete: matches!(d.device_type, DeviceType::Gpu),
            name: d.description,
            kind: d.kind,
            memory_total: d.memory_total,
            memory_free: d.memory_free,
        })
        .collect()
}

impl Voice {
    pub fn load(path: String) -> Result<Self> {
        let model = Model::load(&path).map_err(|e| format!("no se pudo cargar el modelo de voz: {e}"))?;
        let mut voice = Self {
            path,
            session: model.session().map_err(|e| e.to_string())?,
        };
        voice.run(&[0.0; MIN_SAMPLES])?; // la primera pasada prepara la GPU y es más lenta
        Ok(voice)
    }

    pub fn run(&mut self, pcm: &[f32]) -> Result<Vec<Word>> {
        let mut padded;
        let pcm = if pcm.len() < MIN_SAMPLES {
            padded = pcm.to_vec();
            padded.resize(MIN_SAMPLES, 0.0);
            &padded
        } else {
            pcm
        };
        let options = RunOptions {
            language: Some("es".into()),
            timestamps: TimestampKind::Word,
            ..Default::default()
        };
        let result = match self.session.run(pcm, &options) {
            Ok(r) => r,
            // Llegó al límite de texto: lo transcrito hasta ahí sirve.
            Err(e) => e.partial().cloned().ok_or_else(|| format!("no se pudo transcribir: {e}"))?,
        };
        let end = (pcm.len() / 16) as u64;
        if result.words.is_empty() && !result.text.trim().is_empty() {
            // Sin tiempos por palabra, la frase entera ocupa todo el trozo.
            return Ok(vec![Word {
                start_ms: 0,
                end_ms: end,
                text: result.text.trim().into(),
            }]);
        }
        let ms = |t: i64| (t.max(0) as u64).min(end);
        Ok(result
            .words
            .into_iter()
            .map(|w| Word {
                start_ms: ms(w.t0_ms),
                end_ms: ms(w.t1_ms),
                text: w.text.trim().into(),
            })
            .collect())
    }
}
