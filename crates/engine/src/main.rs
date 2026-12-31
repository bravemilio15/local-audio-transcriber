//! Proceso del motor: recibe audio por la entrada estándar y responde texto.
//!
//! Va aparte de la app para que un fallo de la GPU no la cierre, y para que al terminar
//! devuelva toda la memoria de la tarjeta.

mod sounds;
mod speakers;
mod voice;

use std::io::{self, BufReader, BufWriter};

use protocol::{Request, Response};

type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
struct Engine {
    voice: Option<voice::Voice>,
    speakers: Option<speakers::Speakers>,
    sounds: Option<sounds::Sounds>,
}

impl Engine {
    fn handle(&mut self, request: Request, pcm: Vec<f32>) -> Result<Response> {
        Ok(match request {
            Request::Devices => Response::Devices { devices: voice::devices() },
            Request::LoadVoice { path } => {
                if self.voice.as_ref().is_none_or(|v| v.path != path) {
                    self.voice = None; // primero se libera el anterior: no caben dos
                    self.voice = Some(voice::Voice::load(path)?);
                }
                Response::Ok
            }
            Request::Transcribe => Response::Words {
                words: self.voice.as_mut().ok_or("falta cargar el modelo de voz")?.run(&pcm)?,
            },
            Request::LoadSpeakers { path } => {
                self.speakers = Some(speakers::Speakers::start(&path)?);
                Response::Ok
            }
            Request::FeedSpeakers => {
                self.speakers.as_mut().ok_or("falta cargar el modelo de personas")?.feed(pcm)?;
                Response::Ok
            }
            Request::FinishSpeakers => Response::Turns {
                turns: self.speakers.take().ok_or("falta cargar el modelo de personas")?.finish()?,
            },
            Request::LoadSounds { model, labels } => {
                if self.sounds.is_none() {
                    self.sounds = Some(sounds::Sounds::load(model, labels)?);
                }
                Response::Ok
            }
            Request::TagSounds => Response::Tags {
                tags: self.sounds.as_ref().ok_or("falta cargar el modelo de sonidos")?.tag(&pcm),
            },
        })
    }
}

fn main() {
    transcribe_cpp::disable_logging();
    if let Err(e) = transcribe_cpp::init_backends_default() {
        eprintln!("no se pudieron cargar las librerías de cálculo: {e}");
    }
    let (mut input, mut output) = (BufReader::new(io::stdin().lock()), BufWriter::new(io::stdout().lock()));
    let mut engine = Engine::default();
    // Al cerrarse la app se cierra la entrada, y el motor termina.
    while let Ok((request, pcm)) = protocol::read::<Request>(&mut input) {
        let response = engine.handle(request, pcm).unwrap_or_else(|message| Response::Error { message });
        if protocol::write(&mut output, &response, &[]).is_err() {
            break;
        }
    }
}
