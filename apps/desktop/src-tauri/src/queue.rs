//! Los audios que llegan de fuera: "Abrir con", el clic derecho, soltar o pegar.
//!
//! Esperan su turno si hay algo en marcha o si faltan los modelos. Cada archivo se abre al
//! recibirlo: WhatsApp y otras apps pasan copias temporales que pueden borrarse después.

use std::{
    collections::VecDeque,
    ffi::OsString,
    path::{Path, PathBuf},
};

use application::*;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    sessions::{Job, start},
    state::AppState,
};

#[derive(Default)]
pub struct Queue {
    pub waiting: VecDeque<Waiting>,
    problem: Option<String>,
}

pub struct Waiting {
    pub title: String,
    pub audio: Box<dyn AudioSource>,
    /// De dónde salió, si es un archivo que se puede volver a abrir.
    pub file: Option<String>,
}

#[derive(Serialize)]
pub struct View {
    waiting: Vec<String>,
    /// Por qué no se pudo abrir alguno. Se entrega una sola vez.
    problem: Option<String>,
}

/// Rutas de archivos entre los argumentos del programa.
pub fn files(args: impl IntoIterator<Item = OsString>, folder: &Path) -> Vec<PathBuf> {
    args.into_iter()
        .skip(1)
        .filter(|a| !a.to_string_lossy().starts_with("--"))
        .map(|a| folder.join(a))
        .collect()
}

pub fn add_files(app: &AppHandle, paths: Vec<PathBuf>) {
    let opened = paths.into_iter().map(|p| {
        let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
        let audio = media_files::FileSource::open(&p);
        let file = std::path::absolute(&p).unwrap_or(p).to_string_lossy().into_owned();
        (name, Some(file), audio)
    });
    add(app, opened);
}

pub fn add(app: &AppHandle, audios: impl IntoIterator<Item = (String, Option<String>, Result<media_files::FileSource>)>) {
    let state = app.state::<AppState>();
    for (name, file, audio) in audios {
        // Uno que no se puede leer no detiene a los demás.
        let mut queue = state.queue.lock().unwrap();
        match audio {
            Ok(audio) => queue.waiting.push_back(Waiting {
                title: title_from_file(&name),
                audio: Box::new(audio),
                file,
            }),
            Err(e) => queue.problem = Some(format!("{name}: {e}")),
        }
    }
    next(app);
}

/// Empieza el siguiente audio si no hay nada en marcha.
pub fn next(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ready = !state.busy() && state.library().is_ok() && state.needed_models(false).into_iter().all(|m| state.models.ready(m));
    if ready && !state.queue.lock().unwrap().waiting.is_empty() {
        // Si otra sesión se adelantó, este audio sigue en espera y se intenta al terminar.
        let _ = start(app, Job::Next);
    }
    let _ = app.emit("queue", ());
}

pub fn clear(app: &AppHandle) {
    app.state::<AppState>().queue.lock().unwrap().waiting.clear();
    let _ = app.emit("queue", ());
}

pub fn view(state: &AppState) -> View {
    let mut queue = state.queue.lock().unwrap();
    View {
        waiting: queue.waiting.iter().map(|w| w.title.clone()).collect(),
        problem: queue.problem.take(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distingue_archivos_de_opciones() {
        let args = ["app.exe", crate::BACKGROUND, "nota 1.ogg", "/otra/nota.mp3"].map(OsString::from);
        assert_eq!(files(args, Path::new("/casa")), [PathBuf::from("/casa/nota 1.ogg"), "/otra/nota.mp3".into()]);
        assert!(files(["app.exe".into()], Path::new("/casa")).is_empty());
    }

    /// El instalador no puede leer la lista de Rust: aquí se comprueba que coincidan.
    #[test]
    fn el_instalador_registra_todos_los_formatos() {
        let script = include_str!("../installer.nsh");
        let registered: Vec<_> = script.lines().filter_map(|l| l.trim().strip_prefix("!insertmacro ${Accion} ")).collect();
        assert_eq!(registered, media_files::EXTENSIONS);
    }
}
