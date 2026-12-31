//! Transcribe un archivo desde la terminal, con las mismas piezas que la app.
//!
//!     transcriber-cli audio.ogg --modelos carpeta [--srt] [--ligero] [--motor ruta]
//!
//! No deja nada guardado: usa un historial temporal.

use std::{path::PathBuf, sync::Arc};

use application::*;

fn main() -> std::process::ExitCode {
    match transcribe() {
        Ok(()) => 0.into(),
        Err(e) => {
            eprintln!("Error: {e}");
            1.into()
        }
    }
}

fn transcribe() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let (mut file, mut models, mut engine, mut srt, mut quality) = (None, PathBuf::from("models"), None, false, Quality::Auto);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--srt" => srt = true,
            "--ligero" => quality = Quality::Light,
            "--modelos" => models = args.next().ok_or("falta la carpeta de modelos")?.into(),
            "--motor" => engine = args.next().map(PathBuf::from),
            _ => file = Some(PathBuf::from(a)),
        }
    }
    let file = file.ok_or("Uso: transcriber-cli archivo --modelos carpeta [--srt] [--ligero] [--motor ruta]")?;
    let engine = engine.unwrap_or_else(|| {
        std::env::current_exe()
            .unwrap_or_default()
            .with_file_name(format!("transcriber-engine{}", std::env::consts::EXE_SUFFIX))
    });

    let store = Arc::new(model_store::DiskModelStore::new(models));
    let mut needed = vec![ModelId::Light, ModelId::Speakers, ModelId::Sounds, ModelId::SoundLabels];
    if quality != Quality::Light {
        needed.insert(0, ModelId::Large);
    }
    for id in needed.into_iter().filter(|m| !store.ready(*m)) {
        eprintln!("Descargando {} ({} MB)", store.path(id).display(), store.size(id) / 1_000_000);
        store.download(id, &mut |_| true)?;
    }

    let work = tempfile::tempdir()?;
    let key = [0; 32];
    let repo = storage_sqlite::SqliteRepository::open(&work.path().join("h.db"), &key)?;
    let audio = audio_store::EncryptedAudioStore::new(work.path().join("audio"), &key)?;
    let mut client = engine_client::EngineClient::new(engine, store.clone());
    let source = Box::new(media_files::FileSource::open(&file)?);
    let title = title_from_file(&file.to_string_lossy());
    let options = RunOptions {
        new: NewSession {
            title: title.clone(),
            source: "Archivo".into(),
            ..NewSession::default()
        },
        quality,
        speakers: true,
        sounds: true,
        keep_audio: false,
    };
    let failed = std::sync::Mutex::new(None);
    let notify = |p: Progress| match p {
        Progress::Lines { done_ms, .. } => eprintln!("  {} s", done_ms / 1000),
        Progress::Step { step } => eprintln!("  {step:?}"),
        Progress::Notice { notice } => eprintln!("  {notice:?}"),
        Progress::Finished { state, message, people, .. } => {
            eprintln!("  {state:?}, personas: {people}");
            *failed.lock().unwrap() = message;
        }
        _ => {}
    };
    let started = std::time::Instant::now();
    let id = run(
        Deps {
            engine: &mut client,
            models: &*store,
            repo: &repo,
            audio: &audio,
            notify: &notify,
        },
        source,
        None,
        &options,
        &Controls::default(),
    )?;
    eprintln!("  {:.1} s", started.elapsed().as_secs_f32());
    let segments = repo.segments(id)?;
    let name = |s: &domain::Segment| s.speaker.map(|n| format!("Persona {n}"));
    print!(
        "{}",
        if srt {
            domain::to_srt(&segments, name)
        } else {
            domain::to_txt(&title, &segments, name)
        }
    );
    failed.into_inner()?.map_or(Ok(()), |m| Err(m.into()))
}
