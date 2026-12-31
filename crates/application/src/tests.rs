//! La sesión completa con piezas simuladas: motor que se cae, micrófono que se desconecta, etc.

use std::{
    collections::HashMap,
    sync::{Mutex, atomic::Ordering::SeqCst},
};

use domain::{Segment, State, Track, Turn, Word, ms_to_samples, samples_to_ms};

use crate::*;

#[derive(Default)]
struct Repo {
    segments: Mutex<Vec<Segment>>,
    until: Mutex<HashMap<Track, u64>>,
    finished: Mutex<Option<(State, u64, bool)>>,
    trashed: Mutex<bool>,
}

impl TranscriptRepository for Repo {
    fn create(&self, _: &NewSession) -> Result<i64> {
        Ok(1)
    }
    fn append(&self, _: i64, track: Track, segments: &[Segment], until: u64) -> Result<Vec<Segment>> {
        self.segments.lock().unwrap().extend_from_slice(segments);
        assert!(self.until.lock().unwrap().insert(track, until).unwrap_or(0) <= until);
        Ok(segments.to_vec())
    }
    fn saved_until(&self, _: i64, track: Track) -> Result<u64> {
        Ok(self.until.lock().unwrap().get(&track).copied().unwrap_or(0))
    }
    fn replace(&self, _: i64, segments: &[Segment]) -> Result<()> {
        *self.segments.lock().unwrap() = segments.to_vec();
        Ok(())
    }
    fn finish(&self, _: i64, state: State, duration: u64, audio: bool) -> Result<()> {
        *self.finished.lock().unwrap() = Some((state, duration, audio));
        Ok(())
    }
    fn segments(&self, _: i64) -> Result<Vec<Segment>> {
        Ok(self.segments.lock().unwrap().clone())
    }
    fn session(&self, id: i64) -> Result<SessionInfo> {
        let mut who: Vec<_> = self.segments.lock().unwrap().iter().filter_map(|s| s.speaker).collect();
        who.sort_unstable();
        who.dedup();
        Ok(SessionInfo {
            id,
            title: String::new(),
            source: String::new(),
            created: 0,
            duration_ms: 0,
            state: State::Done,
            has_audio: false,
            people: who.len() as u32,
            snippet: None,
        })
    }
    fn trash(&self, _: i64) -> Result<()> {
        *self.trashed.lock().unwrap() = true;
        Ok(())
    }
    fn purge(&self, _: i64) -> Result<Vec<i64>> {
        Ok(vec![1])
    }
    fn list(&self, _: &str) -> Result<Vec<SessionInfo>> {
        unimplemented!()
    }
    fn rename(&self, _: i64, _: &str) -> Result<()> {
        unimplemented!()
    }
    fn speaker_names(&self, _: i64) -> Result<Vec<(u8, String)>> {
        unimplemented!()
    }
    fn name_speaker(&self, _: i64, _: u8, _: &str) -> Result<()> {
        unimplemented!()
    }
    fn merge_speakers(&self, _: i64, _: u8, _: u8) -> Result<()> {
        unimplemented!()
    }
    fn edit(&self, _: i64, _: &str) -> Result<()> {
        unimplemented!()
    }
    fn restore(&self, _: i64) -> Result<()> {
        unimplemented!()
    }
    fn unfinished(&self) -> Result<Vec<SessionInfo>> {
        unimplemented!()
    }
    fn set_file(&self, _: i64, _: &str) -> Result<()> {
        unimplemented!()
    }
    fn file(&self, _: i64) -> Result<Option<String>> {
        unimplemented!()
    }
    fn forget_audio(&self, _: i64) -> Result<()> {
        unimplemented!()
    }
    fn set_logo(&self, _: &str, _: &[u8]) -> Result<()> {
        unimplemented!()
    }
    fn logos(&self) -> Result<Vec<(String, Vec<u8>)>> {
        unimplemented!()
    }
    fn setting(&self, _: &str) -> Result<Option<String>> {
        unimplemented!()
    }
    fn set_setting(&self, _: &str, _: &str) -> Result<()> {
        unimplemented!()
    }
}

type Tracks = std::sync::Arc<Mutex<HashMap<Track, Vec<f32>>>>;

#[derive(Default)]
struct Store {
    data: Tracks,
    deleted: Mutex<bool>,
}
struct Writer(Track, Tracks);
impl AudioWriter for Writer {
    fn write(&mut self, pcm: &[f32]) -> Result<()> {
        self.1.lock().unwrap().entry(self.0).or_default().extend_from_slice(pcm);
        Ok(())
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
impl AudioStore for Store {
    fn writer(&self, _: i64, track: Track) -> Result<Box<dyn AudioWriter>> {
        Ok(Box::new(Writer(track, self.data.clone())))
    }
    fn read(&self, _: i64, track: Track, from: u64, len: u64) -> Result<Vec<f32>> {
        let g = self.data.lock().unwrap();
        let d = g.get(&track).map(Vec::as_slice).unwrap_or(&[]);
        let a = ms_to_samples(from).min(d.len());
        Ok(d[a..(a + ms_to_samples(len)).min(d.len())].to_vec())
    }
    fn duration_ms(&self, _: i64, track: Track) -> Result<u64> {
        Ok(self.data.lock().unwrap().get(&track).map_or(0, |d| samples_to_ms(d.len())))
    }
    fn delete(&self, _: i64) -> Result<()> {
        *self.deleted.lock().unwrap() = true;
        Ok(())
    }
    fn size_bytes(&self) -> u64 {
        0
    }
    fn free_bytes(&self) -> u64 {
        u64::MAX
    }
}

/// Cada trozo produce una palabra por segundo. Falla las veces indicadas.
#[derive(Default)]
struct Engine {
    crashes: u32,
    fed: usize,
    heard: usize,
    model: Option<ModelId>,
}
impl TranscriptionEngine for Engine {
    fn devices(&mut self) -> Result<Vec<Device>> {
        Ok(vec![])
    }
    fn load(&mut self, model: ModelId) -> Result<()> {
        self.model = Some(model);
        Ok(())
    }
    fn loaded(&self) -> Option<ModelId> {
        self.model
    }
    fn transcribe(&mut self, pcm: &[f32]) -> Result<Vec<Word>> {
        if self.crashes > 0 {
            self.crashes -= 1;
            return Err(Error::EngineCrashed);
        }
        self.heard += pcm.len();
        Ok((0..samples_to_ms(pcm.len()) / 1000)
            .map(|i| Word {
                start_ms: i * 1000,
                end_ms: i * 1000 + 900,
                text: format!("p{i}"),
            })
            .collect())
    }
    fn diarize_start(&mut self) -> Result<()> {
        self.fed = 0;
        Ok(())
    }
    fn diarize_feed(&mut self, pcm: &[f32]) -> Result<()> {
        self.fed += pcm.len();
        Ok(())
    }
    fn diarize_finish(&mut self) -> Result<Vec<Turn>> {
        let end = samples_to_ms(self.fed);
        Ok(vec![
            Turn {
                start_ms: 0,
                end_ms: end / 2,
                speaker: 3,
            },
            Turn {
                start_ms: end / 2,
                end_ms: end,
                speaker: 1,
            },
        ])
    }
    fn tag_sounds(&mut self, _: &[f32]) -> Result<Vec<(String, f32)>> {
        Ok(vec![("Music".into(), 0.9), ("Speech".into(), 1.0)])
    }
    fn unload(&mut self) {}
}

struct Models;
impl ModelStore for Models {
    fn ready(&self, model: ModelId) -> bool {
        model != ModelId::Light
    }
    fn size(&self, _: ModelId) -> u64 {
        0
    }
    fn path(&self, _: ModelId) -> std::path::PathBuf {
        unimplemented!()
    }
    fn download(&self, _: ModelId, _: &mut dyn FnMut(u64) -> bool) -> Result<()> {
        unimplemented!()
    }
}

struct File(std::collections::VecDeque<Block>, bool);
impl AudioSource for File {
    fn next(&mut self) -> Result<Block> {
        if self.1 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Ok(self.0.pop_front().unwrap_or(Block::End))
    }
    fn live(&self) -> bool {
        self.1
    }
}
fn file(seconds: usize) -> Box<dyn AudioSource> {
    let blocks = (0..seconds * 10).map(|b| Block::Audio((0..1600).map(|i| 0.3 * ((b * 1600 + i) as f32 * 0.2).sin()).collect()));
    Box::new(File(blocks.collect(), false))
}
fn options() -> RunOptions {
    RunOptions {
        new: NewSession::default(),
        quality: Quality::Auto,
        speakers: true,
        sounds: true,
        keep_audio: false,
    }
}

struct Outcome {
    repo: Repo,
    store: Store,
    events: Vec<Progress>,
    engine: Engine,
}
fn go(main: Box<dyn AudioSource>, mic: Option<Box<dyn AudioSource>>, crashes: u32, controls: &Controls) -> Outcome {
    let (repo, store, events) = (Repo::default(), Store::default(), Mutex::new(vec![]));
    let mut engine = Engine { crashes, ..Default::default() };
    let notify = |p| events.lock().unwrap().push(p);
    run(
        Deps {
            engine: &mut engine,
            models: &Models,
            repo: &repo,
            audio: &store,
            notify: &notify,
        },
        main,
        mic,
        &options(),
        controls,
    )
    .unwrap();
    Outcome {
        repo,
        store,
        events: events.into_inner().unwrap(),
        engine,
    }
}

#[test]
fn archivo_completo() {
    let o = go(file(100), None, 0, &Controls::default());
    assert_eq!(*o.repo.finished.lock().unwrap(), Some((State::Done, 100_000, false)));
    assert!(*o.store.deleted.lock().unwrap(), "sin permiso para conservarlo, el audio se borra");
    assert_eq!(o.engine.heard, 1_600_000, "se transcribió todo el audio");
    let s = o.repo.segments.lock().unwrap();
    assert_eq!(s.iter().filter_map(|s| s.sound.as_deref()).collect::<Vec<_>>(), ["Música"]);
    assert!(s[0].sound.is_some(), "la música va antes de la frase que empieza a la vez");
    let first = s.iter().find(|s| s.sound.is_none()).unwrap();
    assert_eq!((first.speaker, first.start_ms), (Some(1), 0));
    assert_eq!(s.iter().filter_map(|s| s.speaker).max(), Some(2));
    assert!(s.is_sorted_by_key(|s| s.start_ms));
    assert!(matches!(o.events.last(), Some(Progress::Finished { people: 2, message: None, .. })));
}

#[test]
fn si_el_motor_se_cae_se_repite_sin_perder_nada() {
    let o = go(file(60), None, 2, &Controls::default());
    assert_eq!(o.repo.finished.lock().unwrap().unwrap().0, State::Done);
    assert_eq!(o.engine.heard, 960_000);
    assert!(o.events.contains(&Progress::Notice {
        notice: Notice::EngineRestarting
    }));
    assert!(o.events.contains(&Progress::Notice { notice: Notice::EngineBack }));
}

#[test]
fn si_el_motor_no_vuelve_se_conserva_el_audio_y_se_puede_retomar() {
    let o = go(file(60), None, 3, &Controls::default());
    let (state, _, audio) = o.repo.finished.lock().unwrap().unwrap();
    assert_eq!((state, audio), (State::Failed, true));
    assert!(!*o.store.deleted.lock().unwrap());

    let mut engine = Engine::default();
    let total = o.store.duration_ms(1, Track::Main).unwrap();
    recover(
        Deps {
            engine: &mut engine,
            models: &Models,
            repo: &o.repo,
            audio: &o.store,
            notify: &|_| {},
        },
        1,
        &options(),
        &Controls::default(),
    )
    .unwrap();
    assert_eq!(*o.repo.finished.lock().unwrap(), Some((State::Done, total, false)));
    assert_eq!(samples_to_ms(engine.heard), total);
}

#[test]
fn si_se_desconecta_el_microfono_la_app_sigue() {
    let mic = File([Block::Audio(vec![0.1; 1600])].into(), false);
    let o = go(file(20), Some(Box::new(mic)), 0, &Controls::default());
    assert!(o.events.contains(&Progress::Notice { notice: Notice::MicLost }));
    assert_eq!(*o.repo.finished.lock().unwrap(), Some((State::Done, 20_000, false)));
}

#[test]
fn el_microfono_silenciado_no_se_guarda() {
    let controls = Controls::default();
    controls.muted.store(true, SeqCst);
    let o = go(file(20), Some(file(20)), 0, &controls);
    assert!(o.store.data.lock().unwrap()[&Track::Mic].iter().all(|v| *v == 0.0));
    assert!(o.repo.segments.lock().unwrap().iter().all(|s| s.track == Track::Main));
}

#[test]
fn cancelar_no_deja_rastro() {
    let controls = Controls::default();
    controls.cancel.store(true, SeqCst);
    let o = go(file(20), None, 0, &controls);
    assert!(*o.store.deleted.lock().unwrap() && *o.repo.trashed.lock().unwrap());
    assert!(o.repo.finished.lock().unwrap().is_none());
}

#[test]
fn una_app_callada_no_corre_los_tiempos() {
    let blocks: Vec<_> = std::iter::repeat_n(Block::Idle, 300).collect();
    let o = go(Box::new(File(blocks.into(), true)), None, 0, &Controls::default());
    let (_, duration, _) = o.repo.finished.lock().unwrap().unwrap();
    assert!((1000..4000).contains(&duration), "{duration}");
}

#[test]
fn si_falta_un_modelo_usa_el_otro_y_no_lo_cambia_despues() {
    let mut e = Engine::default();
    assert_eq!(prepare(&mut e, &Models, Quality::Auto).unwrap().model, ModelId::Large);
    assert_eq!(
        prepare(&mut e, &Models, Quality::Auto).unwrap(),
        ModelChoice {
            model: ModelId::Large,
            low_memory: false,
            slow: false
        }
    );
}

/// Una fuente que se queda trabada, como cuando la PC se suspende.
struct Stuck(u32);
impl AudioSource for Stuck {
    fn next(&mut self) -> Result<Block> {
        self.0 += 1;
        match self.0 {
            1 => std::thread::sleep(std::time::Duration::from_millis(11_000)),
            5 => return Ok(Block::End),
            _ => {}
        }
        Ok(Block::Audio(vec![0.1; 1600]))
    }
    fn live(&self) -> bool {
        true
    }
}

#[test]
fn suspender_la_pc_no_llena_la_sesion_de_silencio() {
    let o = go(Box::new(Stuck(0)), None, 0, &Controls::default());
    let (_, duration, _) = o.repo.finished.lock().unwrap().unwrap();
    assert!(duration < 1000, "{duration}");
}

#[test]
fn titulos() {
    assert_eq!(title_from_file(r"C:\a\Nota de voz.ogg"), "Nota de voz");
    assert_eq!(title_from_file(".oculto"), ".oculto");
}
