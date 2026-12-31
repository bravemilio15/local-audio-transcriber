use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use application::{Device, ModelId, Result, TranscriptionEngine};
use domain::{Turn, Word};
use engine_client::EngineClient;
use tauri::Manager;

use crate::state::AppState;

/// Tiempo sin uso tras el que se cierra el motor y se libera la GPU.
/// Corto, para devolver pronto la memoria; no cero, porque entre dos audios seguidos se volvería a cargar.
const IDLE: Duration = Duration::from_secs(10);

/// El motor compartido. Se bloquea en cada pedido, no durante toda la sesión:
/// así la captura empieza aunque el modelo todavía se esté cargando.
#[derive(Clone)]
pub struct SharedEngine {
    client: Arc<Mutex<EngineClient>>,
    used: Arc<Mutex<Instant>>,
}

impl SharedEngine {
    pub fn new(client: EngineClient) -> Self {
        Self {
            client: Arc::new(Mutex::new(client)),
            used: Arc::new(Mutex::new(Instant::now())),
        }
    }

    fn client(&self) -> MutexGuard<'_, EngineClient> {
        *self.used.lock().unwrap() = Instant::now();
        self.client.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn release(&self) {
        // Si está ocupado no se espera: el proceso termina igual al cerrarse su entrada.
        if let Ok(mut c) = self.client.try_lock() {
            c.unload();
        }
    }
}

impl TranscriptionEngine for SharedEngine {
    fn devices(&mut self) -> Result<Vec<Device>> {
        self.client().devices()
    }
    fn load(&mut self, model: ModelId) -> Result<()> {
        self.client().load(model)
    }
    fn loaded(&self) -> Option<ModelId> {
        self.client().loaded()
    }
    fn transcribe(&mut self, pcm: &[f32]) -> Result<Vec<Word>> {
        self.client().transcribe(pcm)
    }
    fn diarize_start(&mut self) -> Result<()> {
        self.client().diarize_start()
    }
    fn diarize_feed(&mut self, pcm: &[f32]) -> Result<()> {
        self.client().diarize_feed(pcm)
    }
    fn diarize_finish(&mut self) -> Result<Vec<Turn>> {
        self.client().diarize_finish()
    }
    fn tag_sounds(&mut self, pcm: &[f32]) -> Result<Vec<(String, f32)>> {
        self.client().tag_sounds(pcm)
    }
    fn unload(&mut self) {
        self.client().unload()
    }
}

pub fn release_when_idle(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut checked = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let state = app.state::<AppState>();
            if checked.elapsed() > Duration::from_secs(3600) {
                checked = Instant::now();
                state.expire_audio();
            }
            if !state.busy() && state.engine.used.lock().unwrap().elapsed() > IDLE {
                state.engine.release();
            }
        }
    });
}
