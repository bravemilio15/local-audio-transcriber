use std::{
    path::PathBuf,
    sync::{Arc, Mutex, RwLock, atomic::AtomicBool},
};

use application::*;
use audio_store::EncryptedAudioStore;
use key_store::SystemKeyStore;
use model_store::DiskModelStore;
use storage_sqlite::SqliteRepository;
use tauri::{AppHandle, Manager};

use crate::{ball::Floating, engine::SharedEngine, queue::Queue, sessions::Active};

/// El historial abierto. No existe mientras falte la clave.
pub struct Library {
    pub repo: SqliteRepository,
    pub audio: EncryptedAudioStore,
}

pub struct AppState {
    dir: PathBuf,
    keys: SystemKeyStore,
    library: RwLock<Option<Arc<Library>>>,
    settings: RwLock<Settings>,
    pub models: Arc<DiskModelStore>,
    pub engine: SharedEngine,
    pub catalog: Box<dyn SourceCatalog>,
    pub active: Mutex<Option<Active>>,
    pub queue: Mutex<Queue>,
    pub floating: Floating,
    /// Transcripción que la ventana debe abrir en cuanto cargue.
    pub goto: Mutex<Option<i64>>,
    pub downloading: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(app: &AppHandle) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let dir = app.path().app_local_data_dir()?;
        std::fs::create_dir_all(&dir)?;
        let models = Arc::new(DiskModelStore::new(dir.join("models")));
        let program = std::env::current_exe()?.with_file_name(format!("transcriber-engine{}", std::env::consts::EXE_SUFFIX));
        let state = Self {
            keys: SystemKeyStore::new("Transcriptor local"),
            library: RwLock::default(),
            settings: RwLock::default(),
            engine: SharedEngine::new(engine_client::EngineClient::new(program, models.clone())),
            models,
            catalog: catalog(),
            active: Mutex::default(),
            queue: Mutex::default(),
            floating: Floating::default(),
            goto: Mutex::default(),
            downloading: Arc::default(),
            dir,
        };
        // Si falta la clave, la ventana pide el código de recuperación.
        if let Err(e) = state.open() {
            eprintln!("{e}");
        }
        Ok(state)
    }

    fn database(&self) -> PathBuf {
        self.dir.join("historial.db")
    }

    fn open(&self) -> Result<()> {
        let key = match self.keys.load()? {
            Some(key) => key,
            None if self.database().exists() => return Err(Error::Storage("falta la clave del historial".into())),
            None => self.keys.create()?,
        };
        self.open_with(&key)
    }

    fn open_with(&self, key: &[u8; 32]) -> Result<()> {
        let library = Library {
            repo: SqliteRepository::open(&self.database(), key)?,
            audio: EncryptedAudioStore::new(self.dir.join("audio"), key)?,
        };
        if let Some(json) = library.repo.setting("settings")? {
            *self.settings.write().unwrap() = serde_json::from_str(&json).unwrap_or_default();
        }
        clean(&library, self.settings().audio_days);
        *self.library.write().unwrap() = Some(Arc::new(library));
        Ok(())
    }

    /// Abre el historial con el código de recuperación.
    pub fn unlock(&self, code: &str) -> Result<()> {
        let key = self.keys.restore(code)?;
        self.open_with(&key)
    }

    /// Aparta el historial que no se puede abrir y empieza uno nuevo. No borra nada.
    pub fn start_over(&self) -> Result<()> {
        let fail = |e: std::io::Error| Error::Storage(e.to_string());
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let old = self.dir.join(format!("historial-anterior-{stamp}"));
        std::fs::create_dir_all(&old).map_err(fail)?;
        for name in ["historial.db", "historial.db-wal", "historial.db-shm", "audio"] {
            let from = self.dir.join(name);
            if from.exists() {
                std::fs::rename(from, old.join(name)).map_err(fail)?;
            }
        }
        let key = self.keys.create()?;
        self.open_with(&key)
    }

    pub fn recovery_code(&self) -> Result<String> {
        self.keys.recovery_code()
    }

    pub fn library(&self) -> Result<Arc<Library>> {
        self.library
            .read()
            .unwrap()
            .clone()
            .ok_or_else(|| Error::Storage("El historial está cerrado: falta la clave.".into()))
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    pub fn save_settings(&self, new: Settings) -> Result<()> {
        let json = serde_json::to_string(&new).map_err(|e| Error::Other(e.to_string()))?;
        self.library()?.repo.set_setting("settings", &json)?;
        *self.settings.write().unwrap() = new;
        Ok(())
    }

    pub fn busy(&self) -> bool {
        self.active.lock().unwrap().is_some()
    }

    /// Modelos que hacen falta según el equipo y lo elegido.
    pub fn needed_models(&self, large: bool) -> Vec<ModelId> {
        let mut m = vec![ModelId::Light, ModelId::Speakers, ModelId::Sounds, ModelId::SoundLabels];
        if large {
            m.push(ModelId::Large);
        }
        m
    }
}

/// Borra lo que ya no debe estar: audios vencidos y transcripciones descartadas.
fn clean(library: &Library, days: u32) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    for id in library.repo.purge(i64::MAX).unwrap_or_default() {
        let _ = library.audio.delete(id);
    }
    if days == 0 {
        return;
    }
    for s in library.repo.list("").unwrap_or_default() {
        // Lo que falló conserva su audio: es lo único que permite reintentar.
        if s.has_audio && s.state == domain::State::Done && s.created < now - days as i64 * 86_400 && library.audio.delete(s.id).is_ok() {
            let _ = library.repo.forget_audio(s.id);
        }
    }
}

#[cfg(windows)]
fn catalog() -> Box<dyn SourceCatalog> {
    Box::new(capture_windows::WindowsCatalog::default())
}

#[cfg(not(windows))]
fn catalog() -> Box<dyn SourceCatalog> {
    /// La captura en Linux está pendiente; los archivos sí funcionan.
    struct Pending;
    impl SourceCatalog for Pending {
        fn apps(&self) -> Result<Vec<AppInfo>> {
            Ok(vec![])
        }
        fn microphones(&self) -> Result<Vec<MicInfo>> {
            Ok(vec![])
        }
        fn open_app(&self, _: &AppInfo) -> Result<Box<dyn AudioSource>> {
            Err(Error::Other("La captura todavía no está disponible en Linux.".into()))
        }
        fn open_microphone(&self, _: Option<&str>) -> Result<Box<dyn AudioSource>> {
            Err(Error::Other("La captura todavía no está disponible en Linux.".into()))
        }
    }
    Box::new(Pending)
}
