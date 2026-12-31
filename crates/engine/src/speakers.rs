use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use protocol::Turn;
use transcribe_cpp::{DiarizeOptions, Model};

use crate::Result;

/// Separa personas de corrido: "Persona 1" es la misma de principio a fin aunque dure horas.
///
/// La transmisión toma prestada la sesión, así que ambas viven en su propio hilo.
pub struct Speakers {
    audio: SyncSender<Vec<f32>>,
    result: Receiver<Result<Vec<Turn>>>,
}

impl Speakers {
    pub fn start(path: &str) -> Result<Self> {
        let model = Model::load(path).map_err(|e| format!("no se pudo cargar el modelo de personas: {e}"))?;
        let (audio, input) = sync_channel::<Vec<f32>>(1);
        let (output, result) = sync_channel(1);
        std::thread::spawn(move || {
            let run = || -> std::result::Result<Vec<Turn>, transcribe_cpp::Error> {
                let mut session = model.diarize_session()?;
                let mut stream = session.stream(&DiarizeOptions::default())?;
                let mut any = false;
                for pcm in input {
                    any |= !pcm.is_empty();
                    stream.feed(&pcm)?;
                }
                if !any {
                    return Ok(vec![]);
                }
                Ok(stream
                    .flush()?
                    .segments
                    .iter()
                    .map(|s| Turn {
                        start_ms: s.t0_ms.max(0) as u64,
                        end_ms: s.t1_ms.max(0) as u64,
                        speaker: s.speaker_id.clamp(1, 255) as u8,
                    })
                    .collect())
            };
            let _ = output.send(run().map_err(|e| format!("no se pudieron separar las personas: {e}")));
        });
        Ok(Self { audio, result })
    }

    pub fn feed(&self, pcm: Vec<f32>) -> Result<()> {
        // Si el hilo terminó antes de tiempo, su error explica por qué.
        self.audio.send(pcm).or_else(|_| self.result.recv().unwrap_or(Ok(vec![])).map(|_| ()))
    }

    pub fn finish(self) -> Result<Vec<Turn>> {
        drop(self.audio);
        self.result.recv().map_err(|_| "se interrumpió la separación de personas".to_string())?
    }
}
