use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering::SeqCst,
    time::Duration,
};

use application::*;
use base64::Engine as _;
use domain::{Segment, Track, to_srt, to_txt};
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, State,
    ipc::{Invoke, InvokeBody, Request},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

use crate::{
    listen, queue,
    sessions::{Job, Snapshot, start},
    state::AppState,
    tray,
};

/// Error con un código, para que la ventana ofrezca la salida correcta.
#[derive(Serialize)]
pub struct Failure {
    code: &'static str,
    message: String,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        let code = match e {
            Error::MicBlocked => "micBlocked",
            Error::DiskFull => "diskFull",
            Error::EngineCrashed => "engine",
            _ => "other",
        };
        Self { code, message: e.to_string() }
    }
}
impl From<tauri_plugin_autostart::Error> for Failure {
    fn from(e: tauri_plugin_autostart::Error) -> Self {
        Error::Other(e.to_string()).into()
    }
}
impl From<tauri_plugin_opener::Error> for Failure {
    fn from(e: tauri_plugin_opener::Error) -> Self {
        Error::Other(e.to_string()).into()
    }
}

type Answer<T> = std::result::Result<T, Failure>;

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        boot,
        unlock,
        start_over,
        save_settings,
        device,
        sources,
        prepare_model,
        start_app,
        start_microphone,
        add_files,
        paste,
        add_audio,
        queue_view,
        app_logo,
        logos,
        show_main,
        take_goto,
        crate::ball::ball_ready,
        crate::ball::ball_idle,
        crate::ball::ball_grab,
        crate::ball::ball_drop,
        crate::ball::ball_free,
        crate::ball::ball_stick,
        crate::ball::ball_hide,
        crate::ball::ball_click,
        crate::ball::panel_view,
        crate::ball::panel_height,
        crate::ball::panel_close,
        clear_queue,
        control,
        list,
        open,
        link,
        rename,
        name_speaker,
        merge_speakers,
        edit,
        trash,
        restore,
        erase_all,
        export,
        about,
        save_audio,
        save_original,
        clip,
        retry,
        keep_unfinished,
        recovery_code,
        save_recovery_code,
        download,
        cancel_download,
        import_models,
        install_extension,
        open_mic_settings,
        open_releases,
        open_code
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Boot {
    version: String,
    platform: &'static str,
    locked: bool,
    settings: Settings,
    models: ModelStatus,
    active: Option<Snapshot>,
    unfinished: Vec<SessionInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelStatus {
    /// Hay al menos un modelo de voz: se puede empezar.
    usable: bool,
    large: bool,
    large_missing: u64,
    light_missing: u64,
    downloading: bool,
}

fn model_status(state: &AppState) -> ModelStatus {
    let missing = |large| {
        state
            .needed_models(large)
            .into_iter()
            .filter(|m| !state.models.ready(*m))
            .map(|m| state.models.size(m))
            .sum()
    };
    ModelStatus {
        usable: missing(false) == 0,
        large: state.models.ready(ModelId::Large),
        large_missing: missing(true),
        light_missing: missing(false),
        downloading: state.downloading.load(SeqCst),
    }
}

#[tauri::command(async)]
fn boot(app: AppHandle, state: State<AppState>) -> Answer<Boot> {
    check_update(app.clone());
    let active = state.active.lock().unwrap().as_ref().map(|a| a.snapshot());
    let unfinished = match (&active, state.library()) {
        (None, Ok(l)) => l.repo.unfinished()?,
        _ => vec![],
    };
    Ok(Boot {
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        locked: state.library().is_err(),
        settings: state.settings(),
        models: model_status(&state),
        active,
        unfinished,
    })
}

#[tauri::command(async)]
fn unlock(app: AppHandle, state: State<AppState>, code: String) -> Answer<()> {
    state.unlock(&code)?;
    queue::next(&app);
    Ok(())
}

#[tauri::command(async)]
fn start_over(app: AppHandle, state: State<AppState>) -> Answer<()> {
    state.start_over()?;
    queue::next(&app);
    Ok(())
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Answer<()> {
    if settings.autostart != state.settings().autostart {
        let launch = app.autolaunch();
        if settings.autostart { launch.enable()? } else { launch.disable()? }
    }
    apply(&app, settings)
}

/// Guarda los ajustes y avisa a las demás ventanas y a la bandeja.
pub fn apply(app: &AppHandle, settings: Settings) -> Answer<()> {
    app.state::<AppState>().save_settings(settings.clone())?;
    for label in [crate::ball::BALL, crate::ball::PANEL] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_content_protected(settings.ball_private);
        }
    }
    let _ = app.emit("settings", settings);
    tray::update(app);
    Ok(())
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

#[tauri::command(async)]
fn app_logo(state: State<AppState>, source: AppInfo) -> Option<String> {
    state.catalog.logo(&source).map(|png| data_url(&png))
}

/// Logos de las apps que hay en el historial.
#[tauri::command(async)]
fn logos(state: State<AppState>) -> Answer<std::collections::HashMap<String, String>> {
    Ok(state
        .library()?
        .repo
        .logos()?
        .into_iter()
        .map(|(source, png)| (source, data_url(&png)))
        .collect())
}

/// Abre la ventana, y en ella una transcripción si se pide.
#[tauri::command(async)]
fn show_main(app: AppHandle, state: State<AppState>, document: Option<i64>) {
    crate::ball::close(&app);
    *state.goto.lock().unwrap() = document;
    crate::show_window(&app);
    let _ = app.emit_to("main", "goto", ());
}

#[tauri::command(async)]
fn take_goto(state: State<AppState>) -> Option<i64> {
    state.goto.lock().unwrap().take()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceInfo {
    name: Option<String>,
    total_mb: u64,
    free_mb: u64,
    slow: bool,
}

#[tauri::command(async)]
fn device(state: State<AppState>) -> Answer<DeviceInfo> {
    let devices = state.engine.clone().devices()?;
    let gpu = devices.iter().filter(|d| d.discrete).max_by_key(|d| d.memory_total_mb);
    Ok(DeviceInfo {
        name: gpu.map(|g| g.name.clone()),
        total_mb: gpu.map_or(0, |g| g.memory_total_mb),
        free_mb: gpu.map_or(0, |g| g.memory_free_mb),
        slow: gpu.is_none(),
    })
}

#[derive(Serialize)]
struct Sources {
    apps: Vec<AppInfo>,
    mics: Vec<MicInfo>,
}

#[tauri::command(async)]
fn sources(state: State<AppState>) -> Answer<Sources> {
    // Sin un micrófono la app se puede usar igual.
    Ok(Sources {
        apps: state.catalog.apps()?,
        mics: state.catalog.microphones().unwrap_or_default(),
    })
}

/// Al elegir una fuente se empieza a cargar el modelo, sin esperar a que se pulse el botón.
#[tauri::command(async)]
fn prepare_model(state: State<AppState>) -> Answer<()> {
    if model_status(&state).usable && !state.busy() {
        prepare(&mut state.engine.clone(), &*state.models, state.settings().quality)?;
    }
    Ok(())
}

fn microphone(state: &AppState) -> Result<Option<Box<dyn AudioSource>>> {
    let s = state.settings();
    s.mic.then(|| state.catalog.open_microphone(s.mic_id.as_deref())).transpose()
}

#[tauri::command(async)]
fn start_app(app: AppHandle, state: State<AppState>, source: AppInfo) -> Answer<()> {
    let mic = microphone(&state)?;
    let main = state.catalog.open_app(&source)?;
    if let (Some(png), Ok(l)) = (state.catalog.logo(&source), state.library()) {
        let _ = l.repo.set_logo(&source.name, &png);
    }
    Ok(start(
        &app,
        Job::New {
            main,
            mic,
            title: source.name.clone(),
            source: source.name,
            file: None,
        },
    )?)
}

/// Una conversación en persona: el micrófono es la fuente principal y se separan las voces.
#[tauri::command(async)]
fn start_microphone(app: AppHandle, state: State<AppState>) -> Answer<()> {
    let main = state.catalog.open_microphone(state.settings().mic_id.as_deref())?;
    Ok(start(
        &app,
        Job::New {
            main,
            mic: None,
            title: "Conversación".into(),
            source: "el micrófono".into(),
            file: None,
        },
    )?)
}

#[tauri::command(async)]
fn add_files(app: AppHandle, paths: Vec<PathBuf>) {
    queue::add_files(&app, paths);
}

/// Añade los archivos copiados con Ctrl+C. Devuelve cuántos había.
#[tauri::command(async)]
fn paste(app: AppHandle) -> usize {
    let copied = arboard::Clipboard::new().and_then(|mut c| c.get().file_list()).unwrap_or_default();
    let count = copied.len();
    if count > 0 {
        queue::add_files(&app, copied);
    }
    count
}

/// Un audio pegado que no existe como archivo: llega entero, y su nombre en una cabecera.
#[tauri::command(async)]
fn add_audio(app: AppHandle, request: Request<'_>) -> Answer<()> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Error::Other("no llegó ningún audio".into()).into());
    };
    let name = request
        .headers()
        .get("name")
        .map(|n| percent_encoding::percent_decode(n.as_bytes()).decode_utf8_lossy().into_owned());
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Audio pegado".into());
    let audio = media_files::FileSource::from_bytes(bytes.clone(), &name);
    queue::add(&app, [(name, None, audio)]);
    Ok(())
}

#[tauri::command(async)]
fn queue_view(state: State<AppState>) -> queue::View {
    queue::view(&state)
}

#[tauri::command(async)]
fn clear_queue(app: AppHandle) {
    queue::clear(&app);
}

#[tauri::command(async)]
pub fn control(app: AppHandle, state: State<AppState>, action: String) -> Answer<()> {
    if let Some(a) = state.active.lock().unwrap().as_ref() {
        let c = &a.controls;
        match action.as_str() {
            "pause" => drop(c.paused.fetch_xor(true, SeqCst)),
            "mute" => drop(c.muted.fetch_xor(true, SeqCst)),
            "stop" => c.stop.store(true, SeqCst),
            "cancel" => c.cancel.store(true, SeqCst),
            _ => {}
        }
        let _ = app.emit("controls", a.snapshot());
    }
    tray::update(&app);
    Ok(())
}

#[tauri::command(async)]
fn list(state: State<AppState>, search: String) -> Answer<Vec<SessionInfo>> {
    Ok(state.library()?.repo.list(&search)?)
}

#[derive(Serialize)]
struct Document {
    info: SessionInfo,
    segments: Vec<Segment>,
    /// Cuándo empieza cada palabra, en el orden de `segments`.
    starts: Vec<Vec<u64>>,
    names: Vec<(u8, String)>,
    original: Option<Original>,
}

/// El archivo del que salió, si sigue en su lugar.
#[derive(Serialize)]
struct Original {
    name: String,
    video: bool,
}

#[tauri::command(async)]
fn open(state: State<AppState>, id: i64) -> Answer<Document> {
    let l = state.library()?;
    let mut segments = l.repo.segments(id)?;
    // De cada palabra solo hace falta el comienzo: el texto ya va en la frase.
    let starts = segments
        .iter_mut()
        .map(|s| std::mem::take(&mut s.words).iter().map(|w| w.start_ms).collect())
        .collect();
    let path = l.repo.file(id)?.map(PathBuf::from).filter(|p| p.is_file());
    Ok(Document {
        info: l.repo.session(id)?,
        segments,
        starts,
        names: l.repo.speaker_names(id)?,
        original: path.map(|p| Original {
            name: p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            video: listen::is_video(&p),
        }),
    })
}

/// Une una transcripción con su archivo, elegido por la persona. No se copia.
#[tauri::command(async)]
fn link(state: State<AppState>, id: i64, path: PathBuf) -> Answer<()> {
    let l = state.library()?;
    let expected = l.repo.session(id)?.duration_ms;
    let file = media_files::FileSource::open(&path)?;
    if let Some(total) = file.total_ms().filter(|t| t.abs_diff(expected) > 2000 + expected / 50) {
        let (is, was) = (total / 1000, expected / 1000);
        return Err(Error::Other(format!(
            "Ese archivo dura {}:{:02} y esta transcripción {}:{:02}. Elige el mismo audio o video.",
            is / 60,
            is % 60,
            was / 60,
            was % 60
        ))
        .into());
    }
    Ok(l.repo.set_file(id, &path.to_string_lossy())?)
}

#[tauri::command(async)]
fn rename(state: State<AppState>, id: i64, title: String) -> Answer<()> {
    Ok(state.library()?.repo.rename(id, &title)?)
}

#[tauri::command(async)]
fn name_speaker(state: State<AppState>, id: i64, speaker: u8, name: String) -> Answer<()> {
    Ok(state.library()?.repo.name_speaker(id, speaker, &name)?)
}

#[tauri::command(async)]
fn merge_speakers(state: State<AppState>, id: i64, from: u8, into: u8) -> Answer<()> {
    Ok(state.library()?.repo.merge_speakers(id, from, into)?)
}

#[tauri::command(async)]
fn edit(state: State<AppState>, segment: i64, text: String) -> Answer<()> {
    Ok(state.library()?.repo.edit(segment, &text)?)
}

#[tauri::command(async)]
fn trash(state: State<AppState>, id: i64) -> Answer<()> {
    let l = state.library()?;
    l.repo.trash(id)?;
    // Pasado el tiempo para deshacer, se borra del todo.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(12));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        for id in l.repo.purge(now - 9).unwrap_or_default() {
            let _ = l.audio.delete(id);
        }
    });
    Ok(())
}

#[tauri::command(async)]
fn restore(state: State<AppState>, id: i64) -> Answer<()> {
    Ok(state.library()?.repo.restore(id)?)
}

#[tauri::command(async)]
fn erase_all(state: State<AppState>) -> Answer<()> {
    let l = state.library()?;
    for s in l.repo.list("")? {
        l.repo.trash(s.id)?;
    }
    for id in l.repo.purge(i64::MAX)? {
        l.audio.delete(id)?;
    }
    Ok(())
}

fn label(names: &[(u8, String)], s: &Segment) -> Option<String> {
    match (s.track, s.speaker) {
        (Track::Mic, _) => Some("Tú".into()),
        (_, Some(n)) => Some(names.iter().find(|x| x.0 == n).map_or_else(|| format!("Persona {n}"), |x| x.1.clone())),
        _ => None,
    }
}

/// `path` lo elige la persona en el diálogo de Windows. Sin `path`, devuelve el texto para copiarlo.
#[tauri::command(async)]
fn export(state: State<AppState>, id: i64, path: Option<PathBuf>) -> Answer<String> {
    let l = state.library()?;
    let (info, segments, names) = (l.repo.session(id)?, l.repo.segments(id)?, l.repo.speaker_names(id)?);
    // Con una sola persona, su nombre en cada línea estorba.
    let who = |s: &Segment| if info.people > 1 { label(&names, s) } else { None };
    let srt = path.as_deref().and_then(Path::extension).is_some_and(|e| e.eq_ignore_ascii_case("srt"));
    let text = if srt { to_srt(&segments, who) } else { to_txt(&info.title, &segments, who) };
    if let Some(path) = path {
        std::fs::write(path, &text).map_err(|e| Error::Storage(e.to_string()))?;
        return Ok(String::new());
    }
    Ok(text)
}

/// El nombre de una transcripción y lo que se puede descargar de ella.
#[derive(Serialize)]
struct About {
    title: String,
    audio: bool,
    original: Option<OriginalFile>,
}

#[derive(Serialize)]
struct OriginalFile {
    extension: String,
    video: bool,
}

#[tauri::command(async)]
fn about(state: State<AppState>, id: i64) -> Answer<About> {
    let l = state.library()?;
    let original = l.repo.file(id)?.map(PathBuf::from).filter(|p| p.is_file());
    Ok(About {
        title: l.repo.session(id)?.title,
        audio: listen::duration(&l, id)? > 0,
        original: original.and_then(|p| {
            Some(OriginalFile {
                extension: listen::extension(&p)?,
                video: listen::is_video(&p),
            })
        }),
    })
}

/// Descarga el audio guardado como un `.ogg` normal, sin cifrar.
#[tauri::command(async)]
fn save_audio(state: State<AppState>, id: i64, path: PathBuf) -> Answer<()> {
    let l = state.library()?;
    let total = listen::duration(&l, id)?;
    // Si es el mismo archivo del que salió, no se pisa con una copia de menos calidad.
    if same_file(&l, id, &path)? {
        return Err(Error::Other("Ese es el archivo original. Elige otro nombre.".into()).into());
    }
    whole_file(&path, |file| {
        let mut out = std::io::BufWriter::new(file);
        audio_store::write_ogg(&mut out, total, |from, len| listen::mixed(&l, id, from, len))?;
        std::io::Write::flush(&mut out).map_err(disk)
    })?;
    Ok(())
}

/// Descarga una copia del audio o video del que salió.
#[tauri::command(async)]
fn save_original(state: State<AppState>, id: i64, path: PathBuf) -> Answer<()> {
    let l = state.library()?;
    if same_file(&l, id, &path)? {
        return Ok(()); // ya está ahí
    }
    let from = l.repo.file(id)?.ok_or_else(|| Error::Other("No se sabe de qué archivo salió.".into()))?;
    let mut from = std::fs::File::open(from).map_err(|_| Error::Other("El archivo original ya no está en su carpeta.".into()))?;
    whole_file(&path, |file| std::io::copy(&mut from, file).map(drop).map_err(disk))?;
    Ok(())
}

fn disk(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::StorageFull {
        Error::DiskFull
    } else {
        Error::Storage(e.to_string())
    }
}

fn same_file(l: &crate::state::Library, id: i64, path: &Path) -> Result<bool> {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    Ok(l.repo.file(id)?.is_some_and(|f| real(Path::new(&f)).is_some_and(|f| Some(f) == real(path))))
}

/// Escribe al lado y cambia el nombre al terminar: si algo falla, no queda un archivo a medias.
fn whole_file(path: &Path, write: impl FnOnce(&mut std::fs::File) -> Result<()>) -> Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".parte");
    let part = PathBuf::from(part);
    let done = std::fs::File::create(&part)
        .map_err(disk)
        .and_then(|mut f| write(&mut f))
        .and_then(|()| std::fs::rename(&part, path).map_err(disk));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// Un tramo del audio guardado, como WAV. Para Linux, donde la ventana no lee `sonido:`.
#[tauri::command(async)]
fn clip(state: State<AppState>, id: i64, from_ms: u64, len_ms: u64) -> Answer<tauri::ipc::Response> {
    let l = state.library()?;
    let len_ms = len_ms.min(60_000).min(listen::duration(&l, id)?.saturating_sub(from_ms));
    let mut wav = listen::header(len_ms);
    wav.extend(listen::samples(&l, id, from_ms, len_ms)?);
    Ok(tauri::ipc::Response::new(wav))
}

#[tauri::command(async)]
fn retry(app: AppHandle, state: State<AppState>, id: i64) -> Answer<()> {
    let info = state.library()?.repo.session(id)?;
    Ok(start(&app, Job::Resume(info))?)
}

/// Deja para después una sesión a medias: queda en el historial y se puede retomar.
#[tauri::command(async)]
fn keep_unfinished(state: State<AppState>, id: i64) -> Answer<()> {
    let l = state.library()?;
    let duration = l.audio.duration_ms(id, Track::Main)?.max(l.repo.session(id)?.duration_ms);
    Ok(l.repo.finish(id, domain::State::Failed, duration, true)?)
}

#[tauri::command(async)]
fn recovery_code(state: State<AppState>) -> Answer<String> {
    Ok(state.recovery_code()?)
}

#[tauri::command(async)]
fn save_recovery_code(state: State<AppState>, path: PathBuf) -> Answer<()> {
    let text = format!(
        "Transcriptor local: código de recuperación\n\n{}\n\nAbre tu historial si reinstalas el sistema o cambias de cuenta. Quien tenga este código y tus archivos puede leerlo: guárdalo fuera de esta PC.\n",
        state.recovery_code()?
    );
    Ok(std::fs::write(path, text).map_err(|e| Error::Storage(e.to_string()))?)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Download {
    done: u64,
    total: u64,
    finished: bool,
    error: Option<String>,
}

#[tauri::command(async)]
fn download(app: AppHandle, state: State<AppState>, large: bool) -> Answer<()> {
    let list: Vec<ModelId> = state.needed_models(large).into_iter().filter(|m| !state.models.ready(*m)).collect();
    if state.downloading.swap(true, SeqCst) {
        return Ok(());
    }
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let total = list.iter().map(|m| state.models.size(*m)).sum();
        let mut before = 0;
        let mut error = None;
        let mut last = std::time::Instant::now();
        for m in list {
            let result = state.models.download(m, &mut |n| {
                if last.elapsed() > Duration::from_millis(200) {
                    last = std::time::Instant::now();
                    let _ = app.emit(
                        "download",
                        Download {
                            done: before + n,
                            total,
                            finished: false,
                            error: None,
                        },
                    );
                }
                state.downloading.load(SeqCst)
            });
            if let Err(e) = result {
                error = Some(e.to_string());
                break;
            }
            before += state.models.size(m);
        }
        let cancelled = !state.downloading.swap(false, SeqCst);
        let _ = app.emit(
            "download",
            Download {
                done: before,
                total,
                finished: error.is_none(),
                error: error.filter(|_| !cancelled),
            },
        );
        queue::next(&app);
    });
    Ok(())
}

#[tauri::command(async)]
fn cancel_download(state: State<AppState>) {
    state.downloading.store(false, SeqCst);
}

/// Usa modelos que ya están en el disco en lugar de descargarlos otra vez.
#[tauri::command(async)]
fn import_models(app: AppHandle, state: State<AppState>, folder: PathBuf) -> Answer<usize> {
    let mut last = std::time::Instant::now();
    let found = state.models.import(&folder, &mut |done, total| {
        if last.elapsed() > Duration::from_millis(150) {
            last = std::time::Instant::now();
            let _ = app.emit(
                "download",
                Download {
                    done,
                    total,
                    finished: false,
                    error: None,
                },
            );
        }
    })?;
    queue::next(&app);
    Ok(found)
}

/// Conecta la extensión con la app y abre su carpeta para instalarla.
#[tauri::command(async)]
fn install_extension(app: AppHandle) -> Answer<()> {
    let folder = app.path().resource_dir().map_err(|e| Error::Other(e.to_string()))?.join("extension");
    register_host(&app)?;
    app.opener().open_path(folder.to_string_lossy(), None::<&str>)?;
    Ok(())
}

/// Le dice a cada navegador qué programa puede iniciar la extensión, y solo esa extensión.
fn register_host(app: &AppHandle) -> Result<()> {
    const NAME: &str = "io.github.bravemilio15.transcriptor_local";
    const EXTENSION: &str = include_str!("../../../extension/id.txt");
    let fail = |e: std::io::Error| Error::Other(format!("no se pudo registrar la extensión: {e}"));
    let program = crate::state::companion(app, "transcriber-bridge").map_err(|e| Error::Other(e.to_string()))?;
    let json = serde_json::json!({
        "name": NAME, "description": "Transcriptor local", "path": program, "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{}/", EXTENSION.trim())],
    });
    #[cfg(not(windows))]
    {
        let config = app.path().config_dir().map_err(|e| Error::Other(e.to_string()))?;
        for browser in ["google-chrome", "chromium", "microsoft-edge", "BraveSoftware/Brave-Browser", "vivaldi"] {
            // Solo los navegadores que la persona usa.
            if config.join(browser).is_dir() {
                let hosts = config.join(browser).join("NativeMessagingHosts");
                std::fs::create_dir_all(&hosts).map_err(fail)?;
                std::fs::write(hosts.join(format!("{NAME}.json")), json.to_string()).map_err(fail)?;
            }
        }
    }
    #[cfg(windows)]
    register_in_windows(app, NAME, &json.to_string()).map_err(fail)?;
    Ok(())
}

#[cfg(windows)]
fn register_in_windows(app: &AppHandle, name: &str, json: &str) -> std::io::Result<()> {
    let dir = app.path().app_local_data_dir().map_err(std::io::Error::other)?;
    let manifest = dir.join("extension-host.json");
    std::fs::write(&manifest, json)?;
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    // Brave usa la clave de Chrome.
    for browser in [r"Software\Google\Chrome", r"Software\Microsoft\Edge"] {
        let (key, _) = user.create_subkey(format!(r"{browser}\NativeMessagingHosts\{name}"))?;
        key.set_value("", &manifest.to_string_lossy().as_ref())?;
    }
    Ok(())
}

#[tauri::command(async)]
fn open_mic_settings(app: AppHandle) -> Answer<()> {
    Ok(app.opener().open_url("ms-settings:privacy-microphone", None::<&str>)?)
}

const RELEASES: &str = "https://github.com/bravemilio15/local-audio-transcriber/releases/latest";

#[tauri::command(async)]
fn open_releases(app: AppHandle) -> Answer<()> {
    Ok(app.opener().open_url(RELEASES, None::<&str>)?)
}

#[tauri::command(async)]
fn open_code(app: AppHandle) -> Answer<()> {
    Ok(app.opener().open_url(env!("CARGO_PKG_REPOSITORY"), None::<&str>)?)
}

/// Pregunta a GitHub si hay una versión nueva. No envía ningún dato de la persona.
fn check_update(app: AppHandle) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(move || {
            #[derive(serde::Deserialize)]
            struct Release {
                tag_name: String,
            }
            let url = "https://api.github.com/repos/bravemilio15/local-audio-transcriber/releases/latest";
            let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
            let Ok(mut r) = agent.get(url).header("User-Agent", "transcriptor-local").call() else {
                return;
            };
            let Ok(release) = r.body_mut().read_json::<Release>() else { return };
            let parse = |v: &str| v.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
            let latest = release.tag_name;
            if parse(&latest) > parse(&app.package_info().version.to_string()) {
                std::thread::sleep(Duration::from_secs(2)); // la ventana ya escucha
                let _ = app.emit("update", latest);
            }
        });
    });
}
