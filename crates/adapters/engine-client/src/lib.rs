//! Habla con el proceso del motor por su entrada y salida estándar.

use std::{
    io::{BufReader, BufWriter},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::Arc,
};

use application::{Device, Error, ModelId, ModelStore, Result, TranscriptionEngine};
use domain::{Turn, Word};
use protocol::{Request, Response};

pub struct EngineClient {
    program: PathBuf,
    models: Arc<dyn ModelStore>,
    process: Option<Process>,
}

struct Process {
    child: Child,
    input: BufWriter<ChildStdin>,
    output: BufReader<ChildStdout>,
    voice: Option<ModelId>,
    sounds: bool,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl EngineClient {
    pub fn new(program: PathBuf, models: Arc<dyn ModelStore>) -> Self {
        Self {
            program,
            models,
            process: None,
        }
    }

    pub fn running(&self) -> bool {
        self.process.is_some()
    }

    fn process(&mut self) -> Result<&mut Process> {
        if self.process.is_none() {
            // Con prioridad menor que la del juego; en Windows se pide más abajo.
            #[cfg(target_os = "linux")]
            let mut command = {
                let mut c = Command::new("nice");
                c.args(["-n", "5"]).arg(&self.program);
                c
            };
            #[cfg(not(target_os = "linux"))]
            let mut command = Command::new(&self.program);
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Sin ventana de consola y con prioridad menor que la del juego.
                command.creation_flags(0x0800_0000 | 0x0000_4000);
            }
            let mut child = command.spawn().map_err(|e| Error::Other(format!("no se pudo iniciar el motor: {e}")))?;
            let input = BufWriter::new(child.stdin.take().expect("entrada del motor"));
            let output = BufReader::new(child.stdout.take().expect("salida del motor"));
            self.process = Some(Process {
                child,
                input,
                output,
                voice: None,
                sounds: false,
            });
        }
        Ok(self.process.as_mut().unwrap())
    }

    fn ask(&mut self, request: Request, pcm: &[f32]) -> Result<Response> {
        let p = self.process()?;
        let answer = protocol::write(&mut p.input, &request, pcm).and_then(|_| protocol::read::<Response>(&mut p.output));
        match answer {
            Ok((Response::Error { message }, _)) => Err(Error::Engine(message)),
            Ok((response, _)) => Ok(response),
            Err(_) => {
                self.process = None;
                Err(Error::EngineCrashed)
            }
        }
    }

    fn path(&self, model: ModelId) -> Result<String> {
        if !self.models.ready(model) {
            return Err(Error::Engine("falta descargar un modelo".into()));
        }
        Ok(self.models.path(model).to_string_lossy().into_owned())
    }
}

fn unexpected<T>() -> Result<T> {
    Err(Error::Engine("respuesta inesperada del motor".into()))
}

impl TranscriptionEngine for EngineClient {
    fn devices(&mut self) -> Result<Vec<Device>> {
        let Response::Devices { devices } = self.ask(Request::Devices, &[])? else {
            return unexpected();
        };
        let mb = |b: u64| b / 1_048_576;
        Ok(devices
            .into_iter()
            .map(|d| Device {
                name: d.name,
                kind: d.kind,
                discrete: d.discrete,
                memory_total_mb: mb(d.memory_total),
                memory_free_mb: mb(d.memory_free),
            })
            .collect())
    }

    fn load(&mut self, model: ModelId) -> Result<()> {
        if self.process()?.voice == Some(model) {
            return Ok(());
        }
        let path = self.path(model)?;
        self.ask(Request::LoadVoice { path }, &[])?;
        self.process()?.voice = Some(model);
        Ok(())
    }

    fn loaded(&self) -> Option<ModelId> {
        self.process.as_ref().and_then(|p| p.voice)
    }

    fn transcribe(&mut self, pcm: &[f32]) -> Result<Vec<Word>> {
        let Response::Words { words } = self.ask(Request::Transcribe, pcm)? else {
            return unexpected();
        };
        Ok(words
            .into_iter()
            .map(|w| Word {
                start_ms: w.start_ms,
                end_ms: w.end_ms,
                text: w.text,
            })
            .collect())
    }

    fn diarize_start(&mut self) -> Result<()> {
        let path = self.path(ModelId::Speakers)?;
        self.ask(Request::LoadSpeakers { path }, &[]).map(|_| ())
    }

    fn diarize_feed(&mut self, pcm: &[f32]) -> Result<()> {
        self.ask(Request::FeedSpeakers, pcm).map(|_| ())
    }

    fn diarize_finish(&mut self) -> Result<Vec<Turn>> {
        let Response::Turns { turns } = self.ask(Request::FinishSpeakers, &[])? else {
            return unexpected();
        };
        Ok(turns
            .into_iter()
            .map(|t| Turn {
                start_ms: t.start_ms,
                end_ms: t.end_ms,
                speaker: t.speaker,
            })
            .collect())
    }

    fn tag_sounds(&mut self, pcm: &[f32]) -> Result<Vec<(String, f32)>> {
        if !self.process()?.sounds {
            let (model, labels) = (self.path(ModelId::Sounds)?, self.path(ModelId::SoundLabels)?);
            self.ask(Request::LoadSounds { model, labels }, &[])?;
            self.process()?.sounds = true;
        }
        let Response::Tags { tags } = self.ask(Request::TagSounds, pcm)? else {
            return unexpected();
        };
        Ok(tags)
    }

    fn unload(&mut self) {
        self.process = None;
    }
}
