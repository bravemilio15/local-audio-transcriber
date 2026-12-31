use domain::{Segment, State, Track, Turn, Word};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// El proceso del motor murió. Se puede reiniciar y repetir.
    #[error("el motor se cerró")]
    EngineCrashed,
    #[error("{0}")]
    Engine(String),
    #[error("no se pudo leer el audio: {0}")]
    Audio(String),
    /// El sistema no deja usar el micrófono.
    #[error("el sistema bloquea el micrófono")]
    MicBlocked,
    #[error("no queda espacio en el disco")]
    DiskFull,
    #[error("no se pudo guardar: {0}")]
    Storage(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Qué entrega una fuente cada vez que se le pide audio.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Audio mono a 16 kHz.
    Audio(Vec<f32>),
    /// Aún no hay nada. La fuente ya esperó un poco antes de responder.
    Idle,
    End,
}

pub trait AudioSource: Send {
    fn next(&mut self) -> Result<Block>;
    /// En vivo el tiempo corre aunque no llegue audio; en un archivo, no.
    fn live(&self) -> bool;
    /// Duración total, si se conoce.
    fn total_ms(&self) -> Option<u64> {
        None
    }
}

/// Una aplicación o un micrófono que se puede escuchar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub id: u32,
    pub process: String,
    pub name: String,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MicInfo {
    pub id: String,
    pub name: String,
    pub default: bool,
}

pub trait SourceCatalog: Send + Sync {
    fn apps(&self) -> Result<Vec<AppInfo>>;
    fn microphones(&self) -> Result<Vec<MicInfo>>;
    /// Logo del programa, en PNG.
    fn logo(&self, _app: &AppInfo) -> Option<Vec<u8>> {
        None
    }
    fn open_app(&self, app: &AppInfo) -> Result<Box<dyn AudioSource>>;
    /// `None` usa el micrófono predeterminado.
    fn open_microphone(&self, id: Option<&str>) -> Result<Box<dyn AudioSource>>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub kind: String,
    pub discrete: bool,
    pub memory_total_mb: u64,
    pub memory_free_mb: u64,
}

pub trait TranscriptionEngine: Send {
    /// Arranca el proceso si hace falta.
    fn devices(&mut self) -> Result<Vec<Device>>;
    /// Prepara el modelo de voz. Repetirlo con el mismo modelo no hace nada.
    fn load(&mut self, model: ModelId) -> Result<()>;
    /// Modelo de voz que está cargado ahora.
    fn loaded(&self) -> Option<ModelId>;
    fn transcribe(&mut self, pcm: &[f32]) -> Result<Vec<Word>>;
    fn diarize_start(&mut self) -> Result<()>;
    fn diarize_feed(&mut self, pcm: &[f32]) -> Result<()>;
    fn diarize_finish(&mut self) -> Result<Vec<Turn>>;
    /// Etiquetas de AudioSet con su probabilidad.
    fn tag_sounds(&mut self, pcm: &[f32]) -> Result<Vec<(String, f32)>>;
    /// Cierra el proceso y devuelve toda la memoria de la GPU.
    fn unload(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelId {
    /// Cohere Transcribe 2.
    Large,
    /// Cohere Transcribe 2 Nano.
    Light,
    Speakers,
    Sounds,
    SoundLabels,
}

pub trait ModelStore: Send + Sync {
    fn ready(&self, model: ModelId) -> bool;
    fn size(&self, model: ModelId) -> u64;
    fn path(&self, model: ModelId) -> std::path::PathBuf;
    /// Descarga y verifica. Continúa donde quedó. `progress` devuelve `false` para cancelar.
    fn download(&self, model: ModelId, progress: &mut dyn FnMut(u64) -> bool) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: i64,
    pub title: String,
    pub source: String,
    /// Segundos desde 1970.
    pub created: i64,
    pub duration_ms: u64,
    pub state: State,
    pub has_audio: bool,
    pub people: u32,
    /// Fragmento que coincide con la búsqueda.
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewSession {
    pub title: String,
    pub source: String,
    pub mic: bool,
    /// Ruta del audio o video original, para volver a verlo.
    pub file: Option<String>,
}

pub trait TranscriptRepository: Send + Sync {
    fn create(&self, new: &NewSession) -> Result<i64>;
    /// Guarda las frases de un trozo y anota hasta dónde llegó esa pista. Todo o nada.
    fn append(&self, session: i64, track: Track, segments: &[Segment], saved_until_ms: u64) -> Result<Vec<Segment>>;
    fn saved_until(&self, session: i64, track: Track) -> Result<u64>;
    /// Cambia todo el texto de la sesión. Todo o nada.
    fn replace(&self, session: i64, segments: &[Segment]) -> Result<()>;
    fn finish(&self, session: i64, state: State, duration_ms: u64, has_audio: bool) -> Result<()>;
    fn segments(&self, session: i64) -> Result<Vec<Segment>>;
    fn session(&self, id: i64) -> Result<SessionInfo>;
    fn list(&self, search: &str) -> Result<Vec<SessionInfo>>;
    fn rename(&self, session: i64, title: &str) -> Result<()>;
    fn speaker_names(&self, session: i64) -> Result<Vec<(u8, String)>>;
    fn name_speaker(&self, session: i64, speaker: u8, name: &str) -> Result<()>;
    /// Pasa todo lo de una persona a otra.
    fn merge_speakers(&self, session: i64, from: u8, into: u8) -> Result<()>;
    fn edit(&self, segment: i64, text: &str) -> Result<()>;
    /// Oculta la sesión; se puede deshacer hasta que se llame a `purge`.
    fn trash(&self, session: i64) -> Result<()>;
    fn restore(&self, session: i64) -> Result<()>;
    /// Borra del todo lo ocultado antes de `before` y devuelve sus números.
    fn purge(&self, before: i64) -> Result<Vec<i64>>;
    /// Sesiones que quedaron a medias por un cierre inesperado.
    fn unfinished(&self) -> Result<Vec<SessionInfo>>;
    /// Une una sesión con su audio o video original. El archivo no se copia.
    fn set_file(&self, session: i64, path: &str) -> Result<()>;
    fn file(&self, session: i64) -> Result<Option<String>>;
    fn forget_audio(&self, session: i64) -> Result<()>;
    /// Recuerda el logo de una app mientras haya algo suyo en el historial.
    fn set_logo(&self, source: &str, png: &[u8]) -> Result<()>;
    fn logos(&self) -> Result<Vec<(String, Vec<u8>)>>;
    fn setting(&self, key: &str) -> Result<Option<String>>;
    fn set_setting(&self, key: &str, value: &str) -> Result<()>;
}

pub trait AudioWriter: Send {
    fn write(&mut self, pcm: &[f32]) -> Result<()>;
    /// Escribe en disco lo que falte.
    fn flush(&mut self) -> Result<()>;
}

pub trait AudioStore: Send + Sync {
    fn writer(&self, session: i64, track: Track) -> Result<Box<dyn AudioWriter>>;
    /// Lee un tramo. Devuelve menos si el audio termina antes.
    fn read(&self, session: i64, track: Track, from_ms: u64, len_ms: u64) -> Result<Vec<f32>>;
    fn duration_ms(&self, session: i64, track: Track) -> Result<u64>;
    fn delete(&self, session: i64) -> Result<()>;
    fn size_bytes(&self) -> u64;
    /// Espacio libre en el disco.
    fn free_bytes(&self) -> u64;
}

pub trait KeyStore: Send + Sync {
    /// `None` si nunca se creó o si se perdió el perfil de Windows.
    fn load(&self) -> Result<Option<[u8; 32]>>;
    fn create(&self) -> Result<[u8; 32]>;
    fn recovery_code(&self) -> Result<String>;
    fn restore(&self, code: &str) -> Result<[u8; 32]>;
}
