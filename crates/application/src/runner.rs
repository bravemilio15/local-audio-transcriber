use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

use domain::{Cut, Cutter, Event, Segment, Session, State, Track, samples_to_ms, split_sentences};
use serde::Serialize;

use crate::{Quality, models::prepare, pipeline::post_process, ports::*, timeline::Timeline};

pub const MAX_RESTARTS: u32 = 2;
/// Audio en memoria a la espera del motor. Lo que pase de aquí se relee del disco.
const HELD_CUTS: usize = 20;
/// Se avisa si no se oye nada durante este tiempo.
const SILENT_MS: u64 = 60_000;
/// Al empezar se avisa antes: puede que se haya elegido la app equivocada.
const NEVER_HEARD_MS: u64 = 10_000;
/// La fuente se consulta sin parar: un hueco mayor solo aparece si la PC se suspendió.
const MAX_GAP: usize = 10 * domain::SAMPLE_RATE;
const LOW_DISK: u64 = 500_000_000;
const NO_DISK: u64 = 50_000_000;

/// Botones de la captura, compartidos con la ventana.
#[derive(Default)]
pub struct Controls {
    pub stop: AtomicBool,
    pub paused: AtomicBool,
    pub muted: AtomicBool,
    /// Descarta la sesión entera.
    pub cancel: AtomicBool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Text,
    Speakers,
    Sounds,
    Saving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    /// No se oye nada hace un minuto.
    Silent,
    SoundBack,
    EngineRestarting,
    EngineBack,
    MicLost,
    LowDisk,
    /// Queda poca memoria en la GPU: se usa el modelo ligero.
    LowMemory,
    /// Sin tarjeta dedicada: funciona, pero más lento.
    SlowDevice,
}

/// Lo que la ventana necesita saber mientras trabaja.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Progress {
    Started {
        session: i64,
        total_ms: Option<u64>,
    },
    /// Volumen de 0 a 1 y tiempo grabado. Unas diez veces por segundo.
    Level {
        level: f32,
        mic: f32,
        elapsed_ms: u64,
    },
    Lines {
        segments: Vec<Segment>,
        done_ms: u64,
    },
    Notice {
        notice: Notice,
    },
    Step {
        step: Step,
    },
    Finished {
        session: i64,
        state: State,
        duration_ms: u64,
        people: usize,
        message: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub new: NewSession,
    pub quality: Quality,
    pub speakers: bool,
    pub sounds: bool,
    pub keep_audio: bool,
}

pub struct Deps<'a> {
    pub engine: &'a mut dyn TranscriptionEngine,
    pub models: &'a dyn ModelStore,
    pub repo: &'a dyn TranscriptRepository,
    pub audio: &'a dyn AudioStore,
    pub notify: &'a (dyn Fn(Progress) + Sync),
}

struct Queue {
    items: Mutex<(VecDeque<(Track, Pending)>, bool)>,
    changed: Condvar,
}

/// Un trozo por transcribir. Sin `pcm`, el audio se lee del disco.
struct Pending {
    start: usize,
    end: usize,
    pcm: Option<Vec<f32>>,
}

impl Queue {
    fn push(&self, track: Track, cut: Cut) {
        let mut g = self.items.lock().unwrap();
        let pcm = (g.0.len() < HELD_CUTS).then_some(()).map(|_| cut.pcm.clone());
        g.0.push_back((
            track,
            Pending {
                start: cut.start,
                end: cut.end(),
                pcm,
            },
        ));
        self.changed.notify_all();
    }
    fn close(&self) {
        self.items.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
    fn pop(&self) -> Option<(Track, Pending)> {
        let mut g = self.items.lock().unwrap();
        loop {
            if let Some(x) = g.0.pop_front() {
                self.changed.notify_all();
                return Some(x);
            }
            if g.1 {
                return None;
            }
            g = self.changed.wait(g).unwrap();
        }
    }
    /// Un archivo se lee mucho más rápido de lo que se transcribe: aquí espera.
    fn wait_room(&self, controls: &Controls) {
        let mut g = self.items.lock().unwrap();
        while g.0.len() >= 4 && !g.1 && !controls.cancel.load(SeqCst) && !controls.stop.load(SeqCst) {
            g = self.changed.wait_timeout(g, Duration::from_millis(200)).unwrap().0;
        }
    }
}

struct TrackState {
    track: Track,
    source: Box<dyn AudioSource>,
    writer: Box<dyn AudioWriter>,
    cutter: Cutter,
    time: Timeline,
    open: bool,
}

/// Transcribe una fuente de principio a fin. Bloquea hasta terminar.
pub fn run(deps: Deps, main: Box<dyn AudioSource>, mic: Option<Box<dyn AudioSource>>, options: &RunOptions, controls: &Controls) -> Result<i64> {
    let Deps {
        engine,
        models,
        repo,
        audio,
        notify,
    } = deps;
    let live = main.live();
    if audio.free_bytes() < NO_DISK {
        return Err(Error::DiskFull);
    }
    let id = repo.create(&options.new)?;
    notify(Progress::Started {
        session: id,
        total_ms: main.total_ms(),
    });

    let mut tracks = vec![TrackState::new(Track::Main, main, audio.writer(id, Track::Main)?)];
    if let Some(mic) = mic {
        tracks.push(TrackState::new(Track::Mic, mic, audio.writer(id, Track::Mic)?));
    }
    let session = Mutex::new(Session::new(MAX_RESTARTS));
    session.lock().unwrap().apply(Event::SelectSource);
    session.lock().unwrap().apply(Event::Start);
    let queue = Queue {
        items: Mutex::default(),
        changed: Condvar::new(),
    };

    // La captura va en este hilo y el motor en otro: así el modelo puede tardar sin perder audio.
    let (captured, worked) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let r = transcribe_all(engine, models, repo, audio, notify, id, options.quality, &queue, &session, controls);
            queue.close();
            (r, engine)
        });
        let captured = capture(&mut tracks, live, &queue, &session, controls, audio, notify);
        queue.close();
        (captured, worker.join())
    });
    let (worked, engine) = worked.map_err(|_| Error::Other("error interno al transcribir".into()))?;
    let duration = tracks.iter().map(|t| samples_to_ms(t.time.samples)).max().unwrap_or(0);
    drop(tracks);

    if controls.cancel.load(SeqCst) {
        audio.delete(id)?;
        repo.trash(id)?;
        repo.purge(i64::MAX)?;
        return Ok(id);
    }
    finish(
        engine,
        repo,
        audio,
        notify,
        id,
        options,
        duration,
        session.into_inner().unwrap(),
        captured.err().or(worked.err()),
    )
}

/// Retoma una sesión que quedó a medias, desde lo último guardado.
pub fn recover(deps: Deps, session_id: i64, options: &RunOptions, controls: &Controls) -> Result<i64> {
    let Deps {
        engine,
        models,
        repo,
        audio,
        notify,
    } = deps;
    let mut duration = 0;
    let session = Mutex::new(Session::new(MAX_RESTARTS));
    session.lock().unwrap().apply(Event::SelectSource);
    session.lock().unwrap().apply(Event::Start);
    let total = audio.duration_ms(session_id, Track::Main)?;
    notify(Progress::Started {
        session: session_id,
        total_ms: Some(total),
    });
    let queue = Queue {
        items: Mutex::default(),
        changed: Condvar::new(),
    };
    let mut error = None;
    for track in [Track::Main, Track::Mic] {
        let end = audio.duration_ms(session_id, track)?;
        duration = duration.max(end);
        let mut at = repo.saved_until(session_id, track)?;
        let mut cutter = Cutter::new(domain::ms_to_samples(at));
        while at < end && error.is_none() && !controls.cancel.load(SeqCst) {
            let pcm = audio.read(session_id, track, at, 30_000)?;
            if pcm.is_empty() {
                break;
            }
            at += samples_to_ms(pcm.len());
            let mut cuts = cutter.push(&pcm);
            if at >= end {
                cuts.extend(cutter.finish());
            }
            for cut in cuts {
                session.lock().unwrap().apply(Event::Captured);
                queue.push(track, cut);
            }
            queue.items.lock().unwrap().1 = true;
            error = transcribe_all(engine, models, repo, audio, notify, session_id, options.quality, &queue, &session, controls).err();
        }
    }
    if controls.cancel.load(SeqCst) {
        return Ok(session_id); // sigue disponible para otro intento
    }
    session.lock().unwrap().apply(Event::Stop);
    finish(engine, repo, audio, notify, session_id, options, duration, session.into_inner().unwrap(), error)
}

#[allow(clippy::too_many_arguments)]
fn finish(
    engine: &mut dyn TranscriptionEngine,
    repo: &dyn TranscriptRepository,
    audio: &dyn AudioStore,
    notify: &(dyn Fn(Progress) + Sync),
    id: i64,
    options: &RunOptions,
    duration: u64,
    mut session: Session,
    error: Option<Error>,
) -> Result<i64> {
    // Sin todo el texto se conserva el audio, para poder reintentar.
    let complete = session.saved == session.captured && session.state == State::Finishing;
    let mut message = error.map(|e| e.to_string());
    if !complete {
        repo.finish(id, State::Failed, duration, true)?;
        let message = message.or(Some(Error::EngineCrashed.to_string()));
        notify(Progress::Finished {
            session: id,
            state: State::Failed,
            duration_ms: duration,
            people: 0,
            message,
        });
        return Ok(id);
    }

    let text = repo.segments(id)?;
    let mut step = |s| {
        notify(Progress::Step { step: s });
        true
    };
    // Personas y sonidos son un extra: si fallan, el texto queda igual.
    let mut result = post_process(engine, audio, id, text.clone(), options.speakers, options.sounds, &mut step);
    if matches!(result, Err(Error::EngineCrashed)) {
        engine.unload();
        result = post_process(engine, audio, id, text, options.speakers, options.sounds, &mut step);
    }
    match result {
        Ok(segments) => {
            notify(Progress::Step { step: Step::Saving });
            repo.replace(id, &segments)?;
        }
        Err(e) => message = Some(format!("El texto está completo, pero no se separaron las personas: {e}")),
    }
    session.apply(Event::Finish);
    repo.finish(id, session.state, duration, options.keep_audio)?;
    if !options.keep_audio {
        audio.delete(id)?;
    }
    let people = repo.session(id)?.people as usize;
    notify(Progress::Finished {
        session: id,
        state: session.state,
        duration_ms: duration,
        people,
        message,
    });
    Ok(id)
}

impl TrackState {
    fn new(track: Track, source: Box<dyn AudioSource>, writer: Box<dyn AudioWriter>) -> Self {
        Self {
            track,
            source,
            writer,
            cutter: Cutter::default(),
            time: Timeline::default(),
            open: true,
        }
    }

    fn accept(&mut self, pcm: &[f32], queue: &Queue, session: &Mutex<Session>) -> Result<()> {
        self.writer.write(pcm)?;
        self.time.samples += pcm.len();
        for cut in self.cutter.push(pcm) {
            self.send(cut, queue, session)?;
        }
        Ok(())
    }

    fn send(&mut self, cut: Cut, queue: &Queue, session: &Mutex<Session>) -> Result<()> {
        // El audio llega al disco antes que a la cola: si algo falla, se puede retomar.
        self.writer.flush()?;
        session.lock().unwrap().apply(Event::Captured);
        queue.push(self.track, cut);
        Ok(())
    }
}

/// Reloj que se detiene en pausa.
struct Clock {
    since: Instant,
    before: Duration,
    paused: bool,
}

impl Clock {
    fn set_paused(&mut self, paused: bool) {
        if paused && !self.paused {
            self.before += self.since.elapsed();
        } else if !paused && self.paused {
            self.since = Instant::now();
        }
        self.paused = paused;
    }
    fn ms(&self) -> u64 {
        let running = if self.paused { Duration::ZERO } else { self.since.elapsed() };
        (self.before + running).as_millis() as u64
    }
    /// Vuelve al tiempo grabado: la PC estuvo suspendida y ese rato no existe.
    fn rewind(&mut self, ms: u64) {
        self.since = Instant::now();
        self.before = Duration::from_millis(ms);
    }
}

fn capture(
    tracks: &mut [TrackState],
    live: bool,
    queue: &Queue,
    session: &Mutex<Session>,
    controls: &Controls,
    audio: &dyn AudioStore,
    notify: &(dyn Fn(Progress) + Sync),
) -> Result<()> {
    let mut clock = Clock {
        since: Instant::now(),
        before: Duration::ZERO,
        paused: false,
    };
    let mut levels = [0.0f32; 2];
    let mut last_level = Instant::now();
    let mut last_disk = Instant::now();
    let mut heard_ms = 0;
    let (mut silent, mut low_disk) = (false, false);

    let mut result = (|| -> Result<()> {
        loop {
            if controls.cancel.load(SeqCst) || controls.stop.load(SeqCst) || queue.items.lock().unwrap().1 {
                return Ok(());
            }
            let paused = controls.paused.load(SeqCst);
            clock.set_paused(paused);
            if paused && !live {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            for t in tracks.iter_mut().filter(|t| t.open) {
                let mut pcm = match t.source.next() {
                    Ok(Block::Audio(pcm)) => pcm,
                    Ok(Block::Idle) => Vec::new(),
                    Ok(Block::End) if t.track == Track::Main => return Ok(()),
                    // Sin micrófono la app se sigue oyendo.
                    Ok(Block::End) | Err(_) if t.track == Track::Mic => {
                        t.open = false;
                        notify(Progress::Notice { notice: Notice::MicLost });
                        continue;
                    }
                    Ok(Block::End) => return Ok(()),
                    Err(e) => return Err(e),
                };
                if paused {
                    continue; // se vacía la fuente para no recibir después lo de la pausa
                }
                if t.track == Track::Mic && controls.muted.load(SeqCst) {
                    pcm.fill(0.0);
                }
                let peak = pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let slot = &mut levels[(t.track == Track::Mic) as usize];
                *slot = slot.max(peak);
                if live {
                    let gap = t.time.gap(clock.ms(), pcm.len());
                    if gap > MAX_GAP {
                        clock.rewind(samples_to_ms(t.time.samples));
                    } else if gap > 0 {
                        t.accept(&vec![0.0; gap], queue, session)?;
                    }
                }
                if !pcm.is_empty() {
                    t.accept(&pcm, queue, session)?;
                }
            }
            if !live {
                queue.wait_room(controls);
            }
            if last_level.elapsed() >= Duration::from_millis(100) {
                let elapsed_ms = tracks.iter().map(|t| samples_to_ms(t.time.samples)).max().unwrap_or(0);
                notify(Progress::Level {
                    level: levels[0].min(1.0),
                    mic: levels[1].min(1.0),
                    elapsed_ms,
                });
                if live {
                    if levels.iter().any(|l| *l > 0.002) {
                        heard_ms = clock.ms();
                        if std::mem::take(&mut silent) {
                            notify(Progress::Notice { notice: Notice::SoundBack });
                        }
                    } else if !silent && clock.ms().saturating_sub(heard_ms) > if heard_ms == 0 { NEVER_HEARD_MS } else { SILENT_MS } {
                        silent = true;
                        notify(Progress::Notice { notice: Notice::Silent });
                    }
                }
                levels = [0.0; 2];
                last_level = Instant::now();
            }
            if last_disk.elapsed() > Duration::from_secs(20) {
                last_disk = Instant::now();
                let free = audio.free_bytes();
                if free < NO_DISK {
                    return Err(Error::DiskFull);
                }
                if free < LOW_DISK && !std::mem::replace(&mut low_disk, true) {
                    notify(Progress::Notice { notice: Notice::LowDisk });
                }
            }
        }
    })();

    session.lock().unwrap().apply(Event::Stop);
    if controls.cancel.load(SeqCst) {
        return result;
    }
    for t in tracks {
        // Aunque la captura fallara, lo ya oído se transcribe.
        if let Some(cut) = t.cutter.finish()
            && let Err(e) = t.send(cut, queue, session)
        {
            result = result.and(Err(e));
        }
        result = result.and(t.writer.flush());
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn transcribe_all(
    engine: &mut dyn TranscriptionEngine,
    models: &dyn ModelStore,
    repo: &dyn TranscriptRepository,
    audio: &dyn AudioStore,
    notify: &(dyn Fn(Progress) + Sync),
    id: i64,
    quality: Quality,
    queue: &Queue,
    session: &Mutex<Session>,
    controls: &Controls,
) -> Result<()> {
    let mut announced = false;
    // El modelo se carga ya, no al llegar la primera frase.
    let ready = |engine: &mut dyn TranscriptionEngine| {
        let choice = prepare(engine, models, quality)?;
        if choice.low_memory {
            notify(Progress::Notice { notice: Notice::LowMemory });
        } else if choice.slow {
            notify(Progress::Notice { notice: Notice::SlowDevice });
        }
        Ok(())
    };
    let mut loaded = ready(engine);
    while let Some((track, item)) = queue.pop() {
        if controls.cancel.load(SeqCst) {
            return Ok(());
        }
        let start_ms = samples_to_ms(item.start);
        let pcm = match item.pcm {
            Some(pcm) => pcm,
            None => audio.read(id, track, start_ms, samples_to_ms(item.end - item.start))?,
        };
        let words = loop {
            let attempt = match std::mem::replace(&mut loaded, Ok(())) {
                Ok(()) => engine.transcribe(&pcm),
                Err(e) => Err(e),
            };
            match attempt {
                Ok(words) => break words,
                Err(Error::EngineCrashed) => {
                    let mut s = session.lock().unwrap();
                    s.apply(Event::EngineCrashed);
                    if s.state == State::Failed {
                        return Err(Error::EngineCrashed);
                    }
                    drop(s);
                    notify(Progress::Notice {
                        notice: Notice::EngineRestarting,
                    });
                    announced = true;
                    engine.unload();
                    loaded = ready(engine);
                }
                Err(e) => return Err(e),
            }
        };
        if std::mem::take(&mut announced) {
            notify(Progress::Notice { notice: Notice::EngineBack });
        }
        let words = words
            .into_iter()
            .map(|mut w| {
                w.start_ms += start_ms;
                w.end_ms += start_ms;
                (w, None)
            })
            .collect();
        let done_ms = samples_to_ms(item.end);
        let saved = repo.append(id, track, &split_sentences(track, words), done_ms)?;
        session.lock().unwrap().apply(Event::Saved);
        notify(Progress::Lines { segments: saved, done_ms });
    }
    Ok(())
}

/// Para compartir los botones entre hilos.
pub type SharedControls = Arc<Controls>;
