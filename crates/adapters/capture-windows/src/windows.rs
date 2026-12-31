use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

use application::{AppInfo, AudioSource, Block, Error, MicInfo, Result, SourceCatalog};
use domain::{Decimator, SAMPLE_RATE};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

/// Un programa que sonó hace poco se muestra como "suena ahora", aunque esté en una pausa.
const RECENT: Duration = Duration::from_secs(4);

fn fail(e: impl std::fmt::Display) -> Error {
    let text = e.to_string();
    // E_ACCESSDENIED: la privacidad de Windows no deja usar el micrófono.
    if text.to_lowercase().contains("0x80070005") {
        Error::MicBlocked
    } else {
        Error::Audio(text)
    }
}

pub(crate) fn com() {
    // Repetirlo en el mismo hilo no hace daño.
    let _ = windows_core::init_mta();
}

pub struct WindowsCatalog {
    system: Mutex<System>,
    heard: Mutex<HashMap<String, Instant>>,
}

impl Default for WindowsCatalog {
    fn default() -> Self {
        Self {
            system: Mutex::new(System::new()),
            heard: Mutex::default(),
        }
    }
}

/// WhatsApp, Teams y otras muestran su interfaz con un trozo de Edge, y el sonido sale de ahí.
const WEBVIEW: &str = "msedgewebview2.exe";

/// Volumen a partir del cual se considera que un programa suena.
const AUDIBLE: f32 = 0.001;

fn refresh(system: &mut System) {
    // La línea de comandos dice de qué app es cada trozo de Edge; se lee una vez por proceso.
    let what = ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
}

fn name_of(system: &System, pid: Pid) -> Option<String> {
    Some(system.process(pid)?.name().to_string_lossy().into_owned())
}

fn parent_of(system: &System, pid: Pid) -> Option<Pid> {
    let child = system.process(pid)?;
    let parent = child.parent()?;
    // Windows reutiliza los números: un "padre" más joven que su hijo es otro programa.
    (system.process(parent)?.start_time() <= child.start_time()).then_some(parent)
}

fn descends(system: &System, mut pid: Pid, root: Pid) -> bool {
    for _ in 0..32 {
        if pid == root {
            return true;
        }
        match parent_of(system, pid) {
            Some(p) => pid = p,
            None => break,
        }
    }
    false
}

/// Proceso principal: sube por los padres mientras sean el mismo programa.
///
/// Discord y los navegadores suenan desde un proceso hijo; al capturar el principal
/// se incluyen todos.
fn root(system: &System, start: Pid) -> Option<(Pid, String)> {
    let mut pid = start;
    let mut name = name_of(system, pid)?;
    while let Some(parent) = parent_of(system, pid) {
        match name_of(system, parent) {
            Some(p) if p == name => pid = parent,
            // El dueño del trozo de Edge es la app de verdad.
            Some(p) if name.eq_ignore_ascii_case(WEBVIEW) => {
                pid = parent;
                name = p;
            }
            _ => break,
        }
    }
    if name.eq_ignore_ascii_case(WEBVIEW) {
        // Sin un padre a la vista, el propio Edge dice para quién trabaja.
        let owner = system
            .process(start)?
            .cmd()
            .iter()
            .find_map(|a| a.to_str()?.strip_prefix("--webview-exe-name=").map(str::to_owned))?;
        let main = system.processes().iter().find(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case(&owner));
        return match main {
            Some((main, _)) => root(system, *main),
            None => Some((pid, owner)),
        };
    }
    Some((pid, name))
}

/// Volumen de cada proceso que tiene abierta una salida de sonido.
fn levels() -> Result<HashMap<u32, f32>> {
    com();
    let mut levels: HashMap<u32, f32> = HashMap::new();
    let devices = DeviceEnumerator::new().map_err(fail)?;
    for device in (&devices.get_device_collection(Direction::Render).map_err(fail)?).into_iter().flatten() {
        let Ok(manager) = device.get_iaudiosessionmanager() else {
            continue;
        };
        let Ok(sessions) = manager.get_audiosessionenumerator() else {
            continue;
        };
        for session in (&sessions).into_iter().flatten() {
            let Ok(pid) = session.get_process_id() else {
                continue;
            };
            let peak = session.get_audiometerinformation().and_then(|m| m.get_peak_value()).unwrap_or(0.0);
            let level = levels.entry(pid).or_default();
            *level = level.max(peak);
        }
    }
    Ok(levels)
}

impl SourceCatalog for WindowsCatalog {
    fn apps(&self) -> Result<Vec<AppInfo>> {
        let levels = levels()?;
        let mut system = self.system.lock().unwrap();
        refresh(&mut system);
        let mut heard = self.heard.lock().unwrap();
        let mut found: HashMap<String, (u32, f32)> = HashMap::new();
        let own = std::process::id();
        for (pid, level) in levels {
            let Some((main, name)) = root(&system, Pid::from_u32(pid)) else {
                continue;
            };
            if pid == 0 || main.as_u32() == own {
                continue;
            }
            if level > AUDIBLE {
                heard.insert(name.clone(), Instant::now());
            }
            let entry = found.entry(name).or_insert((main.as_u32(), level));
            if level > entry.1 {
                *entry = (main.as_u32(), level);
            }
        }
        // Windows no sabe que una app puede sonar hasta que suena. Las de llamadas y mensajes
        // se muestran con solo estar abiertas, para elegirlas antes de que alguien hable.
        for pid in system.processes().keys() {
            let Some(name) = name_of(&system, *pid).filter(|n| super::is_chat(n)) else {
                continue;
            };
            if !found.contains_key(&name)
                && let Some((main, name)) = root(&system, *pid)
            {
                found.insert(name, (main.as_u32(), 0.0));
            }
        }
        let mut apps: Vec<AppInfo> = found
            .into_iter()
            .map(|(process, (id, _))| AppInfo {
                id,
                name: super::display_name(&process),
                playing: heard.get(&process).is_some_and(|t| t.elapsed() < RECENT),
                process,
            })
            .collect();
        apps.sort_by_key(|a| (!a.playing, !super::is_chat(&a.process), a.name.to_lowercase()));
        Ok(apps)
    }

    fn logo(&self, app: &AppInfo) -> Option<Vec<u8>> {
        com();
        super::logo::of_process(app.id)
    }

    fn microphones(&self) -> Result<Vec<MicInfo>> {
        com();
        let devices = DeviceEnumerator::new().map_err(fail)?;
        let default = devices.get_default_device(Direction::Capture).and_then(|d| d.get_id()).ok();
        let mut mics: Vec<MicInfo> = (&devices.get_device_collection(Direction::Capture).map_err(fail)?)
            .into_iter()
            .flatten()
            .filter_map(|d| {
                let id = d.get_id().ok()?;
                Some(MicInfo {
                    default: Some(&id) == default.as_ref(),
                    name: d.get_friendlyname().ok()?,
                    id,
                })
            })
            .collect();
        mics.sort_by_key(|m| !m.default);
        Ok(mics)
    }

    fn open_app(&self, app: &AppInfo) -> Result<Box<dyn AudioSource>> {
        Ok(Box::new(AppSource::open(app)?))
    }

    fn open_microphone(&self, id: Option<&str>) -> Result<Box<dyn AudioSource>> {
        let id = id.map(str::to_owned);
        let stream = Stream::open(SAMPLE_RATE, 1, move || {
            let devices = DeviceEnumerator::new()?;
            // Si el elegido ya no está, sigue con el predeterminado.
            let chosen = id.and_then(|id| devices.get_device(&id).ok());
            match chosen {
                Some(d) => d.get_iaudioclient(),
                None => devices.get_default_device(Direction::Capture)?.get_iaudioclient(),
            }
        })?;
        Ok(Box::new(stream))
    }
}

/// Lo que se sabe de la app elegida, actualizado aparte para no frenar la captura.
#[derive(Default)]
struct Watch {
    closed: bool,
    /// Proceso de la app por el que sale el sonido.
    voice: Option<Voice>,
    /// Desde cuándo suena, si suena ahora.
    since: Option<Instant>,
}

#[derive(Clone, Copy)]
struct Voice {
    pid: u32,
    /// Al capturar el proceso principal también se oye este.
    covered: bool,
    level: f32,
}

/// Escucha una app, aunque el sonido salga de otro proceso suyo.
///
/// Windows entrega silencio, sin ningún error, si el proceso elegido no es el que suena. Pasa
/// con los trozos de Edge: capturar la app que los contiene no los incluye. Por eso se compara lo que llega con el medidor de volumen: si la app suena y no llega nada, se
/// pasa al proceso que de verdad está sonando.
struct AppSource {
    main: u32,
    target: u32,
    stream: Stream,
    watch: Arc<Mutex<Watch>>,
    stop: Arc<AtomicBool>,
    heard: Instant,
    switched: Instant,
}

/// Tiempo con la app sonando y sin recibir nada antes de cambiar de proceso.
const DEAF: Duration = Duration::from_millis(600);

fn listen(pid: u32) -> Result<Stream> {
    // Con el formato más común de Windows; el paso a 16 kHz lo hace la app.
    Stream::open(48_000, 2, move || AudioClient::new_application_loopback_client(pid, true).join())
}

/// Proceso de la app que más suena, o el que tiene la salida abierta aunque calle.
fn voice(system: &System, name: &str, main: u32) -> Option<Voice> {
    levels()
        .ok()?
        .into_iter()
        .filter(|(pid, _)| root(system, Pid::from_u32(*pid)).is_some_and(|r| r.1 == name))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(pid, level)| {
            let id = Pid::from_u32(pid);
            let inside_webview = pid != main && name_of(system, id).is_some_and(|n| n.eq_ignore_ascii_case(WEBVIEW));
            Voice {
                pid,
                covered: !inside_webview && descends(system, id, Pid::from_u32(main)),
                level,
            }
        })
}

impl AppSource {
    fn open(app: &AppInfo) -> Result<Self> {
        let mut system = System::new();
        refresh(&mut system);
        let main = app.id;
        // Si ya se sabe que el sonido no depende del principal, se va directo a su origen.
        let target = match voice(&system, &app.process, main) {
            Some(Voice { pid, covered: false, .. }) => pid,
            _ => main,
        };
        let stream = listen(target)?;
        let (watch, stop) = (Arc::new(Mutex::new(Watch::default())), Arc::new(AtomicBool::new(false)));
        let (shared, flag, name) = (watch.clone(), stop.clone(), app.process.clone());
        std::thread::spawn(move || {
            let mut refreshed = Instant::now();
            while !flag.load(Relaxed) {
                if refreshed.elapsed() > Duration::from_secs(1) {
                    refresh(&mut system);
                    refreshed = Instant::now();
                }
                let closed = system.process(Pid::from_u32(main)).is_none();
                let now = voice(&system, &name, main);
                let mut w = shared.lock().unwrap();
                w.closed = closed;
                match now {
                    Some(v) if v.level > AUDIBLE => {
                        if w.since.is_none() || w.voice.is_none_or(|old| old.pid != v.pid) {
                            w.since = Some(Instant::now());
                        }
                    }
                    _ => w.since = None,
                }
                w.voice = now;
                drop(w);
                std::thread::sleep(Duration::from_millis(150));
            }
        });
        let now = Instant::now();
        Ok(Self {
            main,
            target,
            stream,
            watch,
            stop,
            heard: now,
            switched: now,
        })
    }

    /// Cambia de proceso si la app suena y aquí no llega nada.
    fn follow(&mut self) {
        let (voice, since) = {
            let w = self.watch.lock().unwrap();
            (w.voice, w.since)
        };
        let Some(Voice { pid, covered, .. }) = voice else {
            return;
        };
        // La app acaba de abrir su salida de sonido en otro proceso: se cambia antes de que suene.
        let early = !covered && self.target == self.main && self.switched.elapsed() > DEAF / 4;
        if !early {
            let Some(since) = since else { return };
            let deaf = since.elapsed().min(self.heard.elapsed()).min(self.switched.elapsed());
            if deaf < DEAF {
                return;
            }
        }
        self.switched = Instant::now();
        let next = if self.target == pid && covered { self.main } else { pid };
        if next != self.target
            && let Ok(stream) = listen(next)
        {
            self.stream = stream;
            self.target = next;
        }
    }
}

impl AudioSource for AppSource {
    fn next(&mut self) -> Result<Block> {
        // Si la app se cerró, la sesión termina sola.
        if self.watch.lock().unwrap().closed {
            return Ok(Block::End);
        }
        self.follow();
        match self.stream.next() {
            Ok(Block::Audio(pcm)) => {
                if pcm.iter().any(|v| v.abs() > 0.0005) {
                    self.heard = Instant::now();
                }
                Ok(Block::Audio(pcm))
            }
            // El proceso que sonaba terminó, pero la app sigue: se vuelve al principal.
            Ok(Block::End) | Err(_) if self.target != self.main => {
                self.stream = listen(self.main)?;
                self.target = self.main;
                Ok(Block::Idle)
            }
            other => other,
        }
    }

    fn live(&self) -> bool {
        true
    }
}

impl Drop for AppSource {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// Audio que llega desde un hilo propio, para no perder nada si la app se ocupa.
struct Stream {
    audio: Receiver<Result<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    decimate: Option<Decimator>,
}

impl Stream {
    fn open(rate: usize, channels: usize, client: impl FnOnce() -> std::result::Result<AudioClient, wasapi::WasapiError> + Send + 'static) -> Result<Self> {
        // Unos 30 segundos de margen.
        let (send, audio) = sync_channel(3000);
        let (ready, opened) = sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("captura".into())
            .spawn(move || {
                if let Err(e) = capture(rate, channels, client, &ready, &send, &flag) {
                    let _ = ready.try_send(Err(fail(&e)));
                    let _ = send.try_send(Err(fail(e)));
                }
            })
            .map_err(|e| Error::Audio(e.to_string()))?;
        opened
            .recv_timeout(Duration::from_secs(8))
            .map_err(|_| Error::Audio("Windows no respondió al pedir el audio".into()))??;
        Ok(Self {
            audio,
            stop,
            decimate: (rate != SAMPLE_RATE).then(Decimator::default),
        })
    }
}

fn capture(
    rate: usize,
    channels: usize,
    client: impl FnOnce() -> std::result::Result<AudioClient, wasapi::WasapiError>,
    ready: &SyncSender<Result<()>>,
    send: &SyncSender<Result<Vec<f32>>>,
    stop: &AtomicBool,
) -> std::result::Result<(), wasapi::WasapiError> {
    com();
    let mut client = client()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, rate, channels, None);
    client.initialize_client(
        &format,
        Direction::Capture,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        },
        None,
    )?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let _ = ready.send(Ok(()));
    let mut bytes: VecDeque<u8> = VecDeque::new();
    while !stop.load(Relaxed) {
        // Sin sonido no hay avisos: la espera vence y se vuelve a mirar.
        let _ = event.wait_for_event(100);
        while reader.get_next_packet_size()?.unwrap_or(0) > 0 {
            reader.read_from_device_to_deque(&mut bytes)?;
        }
        if !bytes.is_empty() {
            let pcm = bytes.make_contiguous().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
            bytes.clear();
            if send.send(Ok(pcm)).is_err() {
                break;
            }
        }
    }
    let _ = client.stop_stream();
    Ok(())
}

impl AudioSource for Stream {
    fn next(&mut self) -> Result<Block> {
        let mut pcm = match self.audio.recv_timeout(Duration::from_millis(20)) {
            Ok(pcm) => pcm?,
            Err(RecvTimeoutError::Disconnected) => return Ok(Block::End),
            Err(RecvTimeoutError::Timeout) => return Ok(Block::Idle),
        };
        while let Ok(more) = self.audio.try_recv() {
            pcm.extend(more?);
        }
        Ok(Block::Audio(match &mut self.decimate {
            Some(d) => d.push(&pcm),
            None => pcm,
        }))
    }

    fn live(&self) -> bool {
        true
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_sin_fallar_aunque_no_haya_dispositivos() {
        let c = WindowsCatalog::default();
        println!("{:?}\n{:?}", c.apps(), c.microphones());
    }

    #[test]
    fn encuentra_el_proceso_principal() {
        let mut s = System::new();
        refresh(&mut s);
        assert!(root(&s, Pid::from_u32(std::process::id())).is_some());
    }

    /// Captura de verdad a un programa que suena. Se omite si el equipo no tiene salida de audio.
    #[test]
    fn captura_solo_un_programa() {
        com();
        if DeviceEnumerator::new().and_then(|d| d.get_default_device(Direction::Render)).is_err() {
            eprintln!("sin dispositivo de audio: prueba omitida");
            return;
        }
        let me = AppInfo {
            id: std::process::id(),
            process: "prueba".into(),
            name: "Prueba".into(),
            playing: true,
        };
        let mut source = WindowsCatalog::default().open_app(&me).unwrap();
        assert!(matches!(source.next().unwrap(), Block::Idle | Block::Audio(_)));
    }

    fn collect(source: &mut dyn AudioSource, seconds: u64) -> Vec<f32> {
        let (started, mut out) = (Instant::now(), vec![]);
        while started.elapsed() < Duration::from_secs(seconds) {
            if let Block::Audio(pcm) = source.next().unwrap() {
                out.extend(pcm);
            }
        }
        out
    }

    /// Cuánto suena un tono, de 0 a 1.
    fn tone(pcm: &[f32], hz: f32) -> f32 {
        let window = &pcm[..pcm.len() / 1600 * 1600];
        let best = window.chunks(1600).map(|c| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, v) in c.iter().enumerate() {
                let x = std::f32::consts::TAU * hz * i as f32 / SAMPLE_RATE as f32;
                a += v * x.cos();
                b += v * x.sin();
            }
            (a * a + b * b).sqrt() * 2.0 / 1600.0
        });
        best.fold(0.0, f32::max)
    }

    /// Necesita sonido y dos programas en marcha: los prepara `tests/e2e/sound.py`.
    ///
    /// Uno suena a 440 Hz desde un trozo de Edge, como WhatsApp, 4 s de cada 8. El otro, a 1000 Hz.
    #[test]
    #[ignore]
    fn escucha_solo_la_app_elegida() {
        let process = std::env::var("SOUND_APP").unwrap();
        let catalog = WindowsCatalog::default();
        let started = Instant::now();
        let app = loop {
            let apps = catalog.apps().unwrap();
            if let Some(a) = apps.iter().find(|a| a.process.eq_ignore_ascii_case(&process) && a.playing) {
                println!("{apps:#?}");
                break a.clone();
            }
            assert!(started.elapsed() < Duration::from_secs(40), "no aparece {process}: {apps:#?}");
            std::thread::sleep(Duration::from_millis(300));
        };
        let mut system = System::new();
        refresh(&mut system);
        for (pid, level) in levels().unwrap() {
            let pid = Pid::from_u32(pid);
            println!(
                "suena {pid} {level:.3} dueño {:?} depende {}",
                root(&system, pid),
                descends(&system, pid, Pid::from_u32(app.id))
            );
        }

        // Solo el proceso principal, sin seguir al que suena.
        let direct = collect(&mut listen(app.id).unwrap(), 9);
        println!("principal: 440 Hz {:.3}, 1000 Hz {:.3}", tone(&direct, 440.0), tone(&direct, 1000.0));

        // Se empieza en silencio, como quien elige WhatsApp y después reproduce el audio.
        while voice(&system, &app.process, app.id).unwrap().level > AUDIBLE {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut source = catalog.open_app(&app).unwrap();
        let pcm = collect(source.as_mut(), 12);
        let (wanted, other) = (tone(&pcm, 440.0), tone(&pcm, 1000.0));
        println!("siguiendo a la app: 440 Hz {wanted:.3}, 1000 Hz {other:.3}");
        assert!(wanted > 0.02, "no se oyó la app");
        assert!(other < 0.002, "se coló el otro programa");

        // Aunque se apunte a un proceso equivocado de la misma app, se corrige solo.
        let mut source = AppSource::open(&app).unwrap();
        source.stream = listen(std::process::id()).unwrap();
        source.target = std::process::id();
        let pcm = collect(&mut source, 12);
        println!("tras corregirse: 440 Hz {:.3}", tone(&pcm, 440.0));
        assert!(tone(&pcm, 440.0) > 0.02, "no se corrigió");
    }
}
