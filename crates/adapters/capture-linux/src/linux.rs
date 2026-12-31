use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

use application::{AppInfo, AudioSource, Block, Error, MicInfo, Result, SourceCatalog};
use libpulse_binding::stream::Stream;

use crate::{
    desktop::{self, Entry},
    mix::{Voice, mix},
    programs,
    pulse::{self, Client, Output},
};

/// Un programa que sonó hace poco se muestra como "suena ahora", aunque esté en una pausa.
const RECENT: Duration = Duration::from_secs(4);
/// Cada cuánto se busca si la app abrió otra salida de sonido.
const LOOK: Duration = Duration::from_millis(200);
/// Sin salidas ni procesos por este tiempo, la app se cerró.
const GONE: Duration = Duration::from_secs(2);

/// Programas que ejecutan a otros: el nombre útil es el que da la propia app.
fn is_runner(binary: &str) -> bool {
    binary.starts_with("wine") || binary.starts_with("python") || ["java", "electron", "node", "gjs"].contains(&binary)
}

/// El programa dueño de una salida, y su proceso.
fn program(o: &Output) -> Option<(String, u32)> {
    let pid = o.pid.unwrap_or(0);
    if o.notice {
        return None;
    }
    let binary = o.binary.clone().or_else(|| programs::name_of(o.pid?));
    match (binary, &o.app) {
        (Some(b), app) => {
            if let Some((owner, name)) = programs::owner(pid, &b) {
                return Some((name, owner));
            }
            let named = app.clone().filter(|_| is_runner(&b));
            Some((named.unwrap_or(b), pid))
        }
        (None, Some(app)) => Some((app.clone(), pid)),
        // Los filtros de sonido del sistema no son una app.
        (None, None) => None,
    }
}

#[derive(Default)]
pub struct LinuxCatalog {
    heard: Mutex<HashMap<String, Instant>>,
    /// Accesos instalados, y cuándo se leyeron.
    entries: Mutex<Option<(Instant, Arc<Vec<Entry>>)>>,
    /// Identificador de Flatpak de cada programa.
    ids: Mutex<HashMap<String, String>>,
}

impl LinuxCatalog {
    fn entries(&self) -> Arc<Vec<Entry>> {
        let mut kept = self.entries.lock().unwrap();
        match &*kept {
            Some((read, all)) if read.elapsed() < Duration::from_secs(60) => all.clone(),
            _ => {
                let all = Arc::new(desktop::entries());
                *kept = Some((Instant::now(), all.clone()));
                all
            }
        }
    }

    fn display_name(&self, process: &str, said: Option<&str>) -> String {
        let known = match process {
            "brave" => "Brave",
            "chrome" => "Google Chrome",
            "msedge" => "Microsoft Edge",
            "firefox" | "firefox-bin" => "Firefox",
            "Discord" => "Discord",
            "zoom" => "Zoom",
            _ => "",
        };
        if !known.is_empty() {
            return known.into();
        }
        let id = self.ids.lock().unwrap().get(process).cloned();
        if let Some(e) = desktop::find(&self.entries(), process, id.as_deref()) {
            return e.name.clone();
        }
        let mut c = said.unwrap_or(process).trim_end_matches(".exe").chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

impl SourceCatalog for LinuxCatalog {
    fn apps(&self) -> Result<Vec<AppInfo>> {
        let outputs = Client::connect()?.outputs()?;
        let own = std::process::id();
        let mut found: HashMap<String, (u32, Option<String>)> = HashMap::new();
        let mut heard = self.heard.lock().unwrap();
        for o in outputs {
            let Some((process, pid)) = program(&o) else { continue };
            if pid != 0 && programs::descends(pid, own) {
                continue;
            }
            if !o.quiet {
                heard.insert(process.clone(), Instant::now());
            }
            if let Some(id) = o.id {
                self.ids.lock().unwrap().insert(process.clone(), id);
            }
            found.entry(process).or_insert((pid, o.app));
        }
        // Las de llamadas y mensajes se muestran con solo estar abiertas, para elegirlas antes
        // de que alguien hable.
        for pid in programs::all() {
            if let Some(name) = programs::name_of(pid).filter(|n| programs::is_chat(n)) {
                found.entry(name).or_insert((pid, None));
            }
        }
        let mut apps: Vec<AppInfo> = found
            .into_iter()
            .map(|(process, (id, said))| AppInfo {
                id,
                name: self.display_name(&process, said.as_deref()),
                playing: heard.get(&process).is_some_and(|t| t.elapsed() < RECENT),
                process,
            })
            .collect();
        apps.sort_by_key(|a| (!a.playing, !programs::is_chat(&a.process), a.name.to_lowercase()));
        Ok(apps)
    }

    fn logo(&self, app: &AppInfo) -> Option<Vec<u8>> {
        let id = self.ids.lock().unwrap().get(&app.process).cloned();
        desktop::logo(desktop::find(&self.entries(), &app.process, id.as_deref())?)
    }

    fn microphones(&self) -> Result<Vec<MicInfo>> {
        let mics = Client::connect()?.microphones()?;
        Ok(mics
            .into_iter()
            .map(|m| MicInfo {
                id: m.id,
                name: m.name,
                default: m.default,
            })
            .collect())
    }

    fn open_app(&self, app: &AppInfo) -> Result<Box<dyn AudioSource>> {
        let process = app.process.clone();
        Ok(Box::new(Source::open(move |client, send, stop| follow(client, &process, send, stop))?))
    }

    fn open_microphone(&self, id: Option<&str>) -> Result<Box<dyn AudioSource>> {
        let id = id.map(str::to_owned);
        Ok(Box::new(Source::open(move |client, send, stop| {
            // Si el elegido ya no está, sigue con el predeterminado.
            let id = id.filter(|id| client.microphones().is_ok_and(|all| all.iter().any(|m| m.id == *id)));
            let mut stream = client.listen_microphone(id.as_deref())?;
            while !stop.load(Relaxed) {
                client.turn(Duration::from_millis(50))?;
                let Some(pcm) = pulse::read(&mut stream) else {
                    return Err(Error::Audio("se desconectó el micrófono".into()));
                };
                if !pcm.is_empty() && send.send(Ok(pcm)).is_err() {
                    break;
                }
            }
            Ok(())
        })?))
    }
}

/// Escucha todas las salidas de una app, también las que abra después.
fn follow(client: &mut Client, process: &str, send: &SyncSender<Result<Vec<f32>>>, stop: &AtomicBool) -> Result<()> {
    let mut voices: HashMap<u32, (Stream, Voice)> = HashMap::new();
    let mut looked: Option<Instant> = None;
    let mut seen = Instant::now();
    while !stop.load(Relaxed) {
        if looked.is_none_or(|t| t.elapsed() > LOOK) {
            let now: Vec<u32> = client
                .outputs()?
                .iter()
                .filter(|o| program(o).is_some_and(|p| p.0 == process))
                .map(|o| o.index)
                .collect();
            for index in &now {
                if !voices.contains_key(index) {
                    voices.insert(*index, (client.listen_output(*index)?, Voice::default()));
                }
            }
            voices.retain(|index, _| now.contains(index));
            looked = Some(Instant::now());
            // Muchas apps cierran su salida en cada pausa: solo terminó si tampoco hay proceso.
            if !now.is_empty() || (seen.elapsed() > GONE / 2 && programs::running(process)) {
                seen = Instant::now();
            } else if seen.elapsed() > GONE {
                return Ok(());
            }
        }
        client.turn(Duration::from_millis(20))?;
        let now = Instant::now();
        // La que falló se vuelve a abrir en la siguiente búsqueda.
        voices.retain(|_, (stream, voice)| match pulse::read(stream) {
            Some(pcm) if !pcm.is_empty() => {
                voice.push(pcm, now);
                true
            }
            Some(_) => true,
            None => false,
        });
        let pcm = mix(voices.values_mut().map(|v| &mut v.1), now);
        if !pcm.is_empty() && send.send(Ok(pcm)).is_err() {
            break;
        }
    }
    Ok(())
}

/// Audio que llega desde un hilo propio, para no perder nada si la app se ocupa.
struct Source {
    audio: Receiver<Result<Vec<f32>>>,
    stop: Arc<AtomicBool>,
}

impl Source {
    fn open(work: impl FnOnce(&mut Client, &SyncSender<Result<Vec<f32>>>, &AtomicBool) -> Result<()> + Send + 'static) -> Result<Self> {
        // Unos 30 segundos de margen.
        let (send, audio) = sync_channel(1500);
        let (ready, opened) = sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("captura".into())
            .spawn(move || {
                let mut client = match Client::connect() {
                    Ok(c) => c,
                    Err(e) => return drop(ready.send(Err(e))),
                };
                let _ = ready.send(Ok(()));
                if let Err(e) = work(&mut client, &send, &flag) {
                    let _ = send.try_send(Err(e));
                }
            })
            .map_err(|e| Error::Audio(e.to_string()))?;
        opened
            .recv_timeout(Duration::from_secs(8))
            .map_err(|_| Error::Audio("el sistema de sonido no responde".into()))??;
        Ok(Self { audio, stop })
    }
}

impl AudioSource for Source {
    fn next(&mut self) -> Result<Block> {
        let mut pcm = match self.audio.recv_timeout(Duration::from_millis(20)) {
            Ok(pcm) => pcm?,
            Err(RecvTimeoutError::Disconnected) => return Ok(Block::End),
            Err(RecvTimeoutError::Timeout) => return Ok(Block::Idle),
        };
        while let Ok(more) = self.audio.try_recv() {
            pcm.extend(more?);
        }
        Ok(Block::Audio(pcm))
    }

    fn live(&self) -> bool {
        true
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use domain::SAMPLE_RATE;

    use super::*;

    fn output(binary: Option<&str>, app: Option<&str>) -> Output {
        Output {
            binary: binary.map(Into::into),
            app: app.map(Into::into),
            ..Output::default()
        }
    }

    #[test]
    fn distingue_el_programa_de_quien_lo_ejecuta() {
        let of = |b, a| program(&output(b, a)).map(|p| p.0);
        assert_eq!(of(Some("brave"), Some("Brave")).unwrap(), "brave");
        assert_eq!(of(Some("wine64-preloader"), Some("juego.exe")).unwrap(), "juego.exe");
        assert_eq!(of(None, Some("mpv")).unwrap(), "mpv");
        assert_eq!(of(None, None), None);
        assert!(
            program(&Output {
                notice: true,
                ..output(Some("x"), None)
            })
            .is_none()
        );
        let catalog = LinuxCatalog::default();
        assert_eq!(catalog.display_name("juego.exe", None), "Juego");
        assert_eq!(catalog.display_name("brave", None), "Brave");
    }

    fn collect(source: &mut dyn AudioSource, seconds: f32) -> Vec<f32> {
        let (started, mut out) = (Instant::now(), vec![]);
        while started.elapsed() < Duration::from_secs_f32(seconds) {
            if let Block::Audio(pcm) = source.next().unwrap() {
                out.extend(pcm);
            }
        }
        out
    }

    /// Cuánto suena un tono, de 0 a 1.
    fn tone(pcm: &[f32], hz: f32) -> f32 {
        let best = pcm.as_chunks::<1600>().0.iter().map(|c| {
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

    /// Necesita sonido y programas en marcha: los prepara `tests/e2e/sound_linux.py`.
    ///
    /// `una-app` suena a 440 Hz, y a los 3 s abre otra salida a 700 Hz. `otra-app`, a 1000 Hz.
    /// El micrófono de prueba, a 300 Hz.
    #[test]
    #[ignore]
    fn escucha_solo_la_app_elegida() {
        let catalog = LinuxCatalog::default();
        let started = Instant::now();
        let app = loop {
            let apps = catalog.apps().unwrap();
            if let Some(a) = apps.iter().find(|a| a.process == "una-app" && a.playing) {
                assert!(apps.iter().any(|a| a.process == "otra-app"), "{apps:#?}");
                break a.clone();
            }
            assert!(started.elapsed() < Duration::from_secs(20), "no aparece: {apps:#?}");
            std::thread::sleep(Duration::from_millis(200));
        };
        let mics = catalog.microphones().unwrap();
        println!("{app:?}\n{mics:?}");
        let mut mic = catalog.open_microphone(None).unwrap();
        let voice = collect(mic.as_mut(), 1.5);
        assert!(tone(&voice, 300.0) > 0.05, "no se oyó el micrófono: {:.3}", tone(&voice, 300.0));

        let mut source = catalog.open_app(&app).unwrap();
        let pcm = collect(source.as_mut(), 6.0);
        let (first, second, other) = (tone(&pcm, 440.0), tone(&pcm, 700.0), tone(&pcm, 1000.0));
        println!("{} ms: 440 Hz {first:.3}, 700 Hz {second:.3}, 1000 Hz {other:.3}", pcm.len() / 16);
        assert!(first > 0.05 && second > 0.05, "faltó una salida de la app");
        assert!(other < 0.002, "se coló el otro programa");
        assert!((5000..6500).contains(&(pcm.len() / 16)), "faltó o sobró audio");

        // Al cerrarse la app, la captura termina sola.
        let _ = std::process::Command::new("pkill").args(["-x", "una-app"]).status();
        let closed = Instant::now();
        while source.next().unwrap() != Block::End {
            assert!(closed.elapsed() < Duration::from_secs(8), "no terminó");
        }
    }
}
