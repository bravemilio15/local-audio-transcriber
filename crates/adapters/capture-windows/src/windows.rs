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
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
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

fn com() {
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

fn name_of(system: &System, pid: Pid) -> Option<String> {
    Some(system.process(pid)?.name().to_string_lossy().into_owned())
}

/// Proceso principal: sube por los padres mientras sean el mismo programa.
///
/// Discord y los navegadores suenan desde un proceso hijo; al capturar el principal
/// se incluyen todos.
fn root(system: &System, mut pid: Pid) -> Option<(Pid, String)> {
    let mut name = name_of(system, pid)?;
    for _ in 0..16 {
        let Some(parent) = system.process(pid).and_then(|p| p.parent()) else {
            break;
        };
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
    Some((pid, name))
}

impl SourceCatalog for WindowsCatalog {
    fn apps(&self) -> Result<Vec<AppInfo>> {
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
        let mut system = self.system.lock().unwrap();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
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
            if level > 0.001 {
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
        let pid = app.id;
        // Con el formato más común de Windows; el paso a 16 kHz lo hace la app.
        Stream::open(48_000, 2, Some(pid), move || AudioClient::new_application_loopback_client(pid, true).join())
    }

    fn open_microphone(&self, id: Option<&str>) -> Result<Box<dyn AudioSource>> {
        let id = id.map(str::to_owned);
        Stream::open(SAMPLE_RATE, 1, None, move || {
            let devices = DeviceEnumerator::new()?;
            // Si el elegido ya no está, sigue con el predeterminado.
            let chosen = id.and_then(|id| devices.get_device(&id).ok());
            match chosen {
                Some(d) => d.get_iaudioclient(),
                None => devices.get_default_device(Direction::Capture)?.get_iaudioclient(),
            }
        })
    }
}

/// Audio que llega desde un hilo propio, para no perder nada si la app se ocupa.
struct Stream {
    audio: Receiver<Result<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    decimate: Option<Decimator>,
    process: Option<(Pid, System, Instant)>,
}

impl Stream {
    fn open(
        rate: usize,
        channels: usize,
        pid: Option<u32>,
        client: impl FnOnce() -> std::result::Result<AudioClient, wasapi::WasapiError> + Send + 'static,
    ) -> Result<Box<dyn AudioSource>> {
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
        Ok(Box::new(Self {
            audio,
            stop,
            decimate: (rate != SAMPLE_RATE).then(Decimator::default),
            process: pid.map(|p| (Pid::from_u32(p), System::new(), Instant::now())),
        }))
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
            Err(RecvTimeoutError::Timeout) => {
                // Si la app se cerró, la sesión termina sola.
                if let Some((pid, system, checked)) = &mut self.process
                    && checked.elapsed() > Duration::from_secs(2)
                {
                    *checked = Instant::now();
                    if system.refresh_processes_specifics(ProcessesToUpdate::Some(&[*pid]), true, ProcessRefreshKind::nothing()) == 0 {
                        return Ok(Block::End);
                    }
                }
                return Ok(Block::Idle);
            }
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
        s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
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
}
