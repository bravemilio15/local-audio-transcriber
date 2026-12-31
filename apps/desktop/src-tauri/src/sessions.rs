use std::sync::{Arc, atomic::Ordering::SeqCst};

use application::*;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{queue, state::AppState, tray};

/// La transcripción en curso. Solo hay una a la vez.
pub struct Active {
    pub controls: Arc<Controls>,
    pub title: String,
    pub source: String,
    pub mic: bool,
    pub live: bool,
    /// No se oye nada desde hace rato.
    pub silent: bool,
    pub session: Option<i64>,
}

/// Lo que necesita una ventana recién abierta para ponerse al día.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    title: String,
    source: String,
    mic: bool,
    live: bool,
    paused: bool,
    muted: bool,
    session: Option<i64>,
}

impl Active {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            title: self.title.clone(),
            source: self.source.clone(),
            mic: self.mic,
            live: self.live,
            paused: self.controls.paused.load(SeqCst),
            muted: self.controls.muted.load(SeqCst),
            session: self.session,
        }
    }
}

pub enum Job {
    New {
        main: Box<dyn AudioSource>,
        mic: Option<Box<dyn AudioSource>>,
        title: String,
        source: String,
        file: Option<String>,
    },
    Resume(SessionInfo),
    /// El primero de los audios en espera.
    Next,
}

pub fn start(app: &AppHandle, job: Job) -> Result<()> {
    let state = app.state::<AppState>();
    let library = state.library()?;
    let settings = state.settings();
    let controls = Arc::new(Controls::default());
    let (job, title, source, mic, file) = {
        let mut active = state.active.lock().unwrap();
        if active.is_some() {
            return Err(Error::Other("Ya hay una transcripción en curso.".into()));
        }
        // Con el turno asegurado se saca de la espera: así nunca se pierde un audio.
        let job = match job {
            Job::Next => match state.queue.lock().unwrap().waiting.pop_front() {
                Some(w) => Job::New {
                    main: w.audio,
                    mic: None,
                    title: w.title,
                    source: "Archivo".into(),
                    file: w.file,
                },
                None => return Ok(()),
            },
            job => job,
        };
        let (title, source, mic, live, file) = match &job {
            Job::New {
                main,
                mic,
                title,
                source,
                file,
            } => (title.clone(), source.clone(), mic.is_some(), main.live(), file.clone()),
            Job::Resume(s) => (s.title.clone(), s.source.clone(), false, false, None),
            Job::Next => unreachable!("se cambió arriba"),
        };
        *active = Some(Active {
            controls: controls.clone(),
            title: title.clone(),
            source: source.clone(),
            mic,
            live,
            silent: false,
            session: None,
        });
        (job, title, source, mic, file)
    };
    let _ = app.emit_to(crate::ball::BALL, "opening", ());
    let options = RunOptions {
        new: NewSession { title, source, mic, file },
        quality: settings.quality,
        speakers: settings.speakers,
        sounds: settings.sounds,
        keep_audio: settings.keep_audio,
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let notify = |p: Progress| {
            if let Progress::Started { session, .. } = &p
                && let Some(a) = state.active.lock().unwrap().as_mut()
            {
                a.session = Some(*session);
            }
            if matches!(p, Progress::Finished { .. }) {
                // La ventana puede empezar otra en cuanto recibe este aviso.
                *state.active.lock().unwrap() = None;
            }
            let _ = app.emit("progress", &p);
            if let Progress::Notice {
                notice: notice @ (Notice::Silent | Notice::SoundBack),
            } = &p
            {
                if let Some(a) = state.active.lock().unwrap().as_mut() {
                    a.silent = *notice == Notice::Silent;
                }
                tray::update(&app);
            }
        };
        let mut engine = state.engine.clone();
        let deps = Deps {
            engine: &mut engine,
            models: &*state.models,
            repo: &library.repo,
            audio: &library.audio,
            notify: &notify,
        };
        tray::update(&app);
        let result = match job {
            Job::New { main, mic, .. } => run(deps, main, mic, &options, &controls),
            Job::Resume(s) => recover(deps, s.id, &options, &controls),
            Job::Next => unreachable!("se cambió arriba"),
        };
        *state.active.lock().unwrap() = None;
        if let Err(e) = result {
            let _ = app.emit("failed", e.to_string());
        } else if controls.cancel.load(SeqCst) {
            let _ = app.emit("cancelled", ());
        }
        tray::update(&app);
        queue::next(&app);
    });
    Ok(())
}
