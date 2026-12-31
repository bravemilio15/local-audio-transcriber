//! Conversación con el servidor de sonido: qué suena, qué micrófonos hay y grabar una salida.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use application::{Error, Result};
use domain::SAMPLE_RATE;
use libpulse_binding::{
    callbacks::ListResult,
    context::{Context, FlagSet, State},
    def::BufferAttr,
    mainloop::standard::Mainloop,
    operation::{Operation, State as Progress},
    proplist::Proplist,
    sample::{Format, Spec},
    stream::{FlagSet as StreamFlags, PeekResult, State as StreamState, Stream},
    time::MicroSeconds,
};

/// Cada cuánto entrega audio el servidor: 20 ms.
const PIECE: u32 = (SAMPLE_RATE / 50 * 4) as u32;

fn fail(what: impl std::fmt::Display) -> Error {
    Error::Audio(what.to_string())
}

/// Una salida de sonido abierta por un programa.
#[derive(Clone, Debug, Default)]
pub struct Output {
    pub index: u32,
    /// Está en pausa o en silencio.
    pub quiet: bool,
    pub pid: Option<u32>,
    pub binary: Option<String>,
    pub app: Option<String>,
    /// Identificador de Flatpak.
    pub id: Option<String>,
    pub notice: bool,
}

pub struct Microphone {
    pub id: String,
    pub name: String,
    pub default: bool,
}

pub struct Client {
    // El orden importa: la conexión se suelta antes que su bucle.
    context: Context,
    mainloop: Mainloop,
}

impl Client {
    pub fn connect() -> Result<Self> {
        let mainloop = Mainloop::new().ok_or_else(|| fail("falta memoria"))?;
        let mut context = Context::new(&mainloop, "Transcriptor local").ok_or_else(|| fail("falta memoria"))?;
        context
            .connect(None, FlagSet::NOAUTOSPAWN, None)
            .map_err(|_| fail("el sistema de sonido no responde"))?;
        let mut client = Self { context, mainloop };
        let started = Instant::now();
        loop {
            match client.context.get_state() {
                State::Ready => return Ok(client),
                State::Failed | State::Terminated => return Err(fail("el sistema de sonido no responde")),
                _ if started.elapsed() > Duration::from_secs(5) => return Err(fail("el sistema de sonido no responde")),
                _ => client.turn(Duration::from_millis(50))?,
            }
        }
    }

    pub fn alive(&self) -> bool {
        self.context.get_state() == State::Ready
    }

    /// Atiende lo que llegue, esperando como mucho `wait`.
    pub fn turn(&mut self, wait: Duration) -> Result<()> {
        let lost = |_| fail("se perdió la conexión con el sonido");
        self.mainloop.prepare(Some(MicroSeconds(wait.as_micros() as u64))).map_err(lost)?;
        self.mainloop.poll().map_err(lost)?;
        self.mainloop.dispatch().map_err(lost)?;
        Ok(())
    }

    fn finish<T: ?Sized>(&mut self, operation: Operation<T>) -> Result<()> {
        let started = Instant::now();
        while operation.get_state() == Progress::Running {
            if !self.alive() || started.elapsed() > Duration::from_secs(3) {
                return Err(fail("el sistema de sonido no responde"));
            }
            self.turn(Duration::from_millis(50))?;
        }
        Ok(())
    }

    pub fn outputs(&mut self) -> Result<Vec<Output>> {
        // Las apps que hablan directo con PipeWire solo se identifican en su conexión.
        let clients: Rc<RefCell<Vec<(u32, Output)>>> = Rc::default();
        let into = clients.clone();
        let o = self.context.introspect().get_client_info_list(move |r| {
            if let ListResult::Item(c) = r {
                into.borrow_mut().push((c.index, identity(&c.proplist)));
            }
        });
        self.finish(o)?;
        let found: Rc<RefCell<Vec<Output>>> = Rc::default();
        let into = found.clone();
        let o = self.context.introspect().get_sink_input_info_list(move |r| {
            if let ListResult::Item(i) = r {
                let own = identity(&i.proplist);
                let client = clients.borrow().iter().find(|c| Some(c.0) == i.client).map(|c| c.1.clone()).unwrap_or_default();
                into.borrow_mut().push(Output {
                    index: i.index,
                    quiet: i.corked || i.mute,
                    pid: own.pid.or(client.pid),
                    binary: own.binary.or(client.binary),
                    app: own.app.or(client.app),
                    id: own.id.or(client.id),
                    notice: own.notice,
                });
            }
        });
        self.finish(o)?;
        Ok(found.take())
    }

    pub fn microphones(&mut self) -> Result<Vec<Microphone>> {
        let default: Rc<RefCell<Option<String>>> = Rc::default();
        let into = default.clone();
        let o = self
            .context
            .introspect()
            .get_server_info(move |s| *into.borrow_mut() = s.default_source_name.as_ref().map(|n| n.to_string()));
        self.finish(o)?;
        let default = default.take();
        let found: Rc<RefCell<Vec<Microphone>>> = Rc::default();
        let into = found.clone();
        let o = self.context.introspect().get_source_info_list(move |r| {
            if let ListResult::Item(s) = r
                && s.monitor_of_sink.is_none()
                && let Some(id) = s.name.as_ref().map(|n| n.to_string())
            {
                into.borrow_mut().push(Microphone {
                    default: Some(&id) == default.as_ref(),
                    name: s.description.as_ref().map_or_else(|| id.clone(), |d| d.to_string()),
                    id,
                });
            }
        });
        self.finish(o)?;
        let mut mics = found.take();
        mics.sort_by_key(|m| !m.default);
        Ok(mics)
    }

    fn record(&mut self) -> Result<Stream> {
        // El servidor ya entrega mono a 16 kHz, lo que piden los modelos.
        let spec = Spec {
            format: Format::FLOAT32NE,
            channels: 1,
            rate: SAMPLE_RATE as u32,
        };
        Stream::new(&mut self.context, "Transcripción", &spec, None).ok_or_else(|| fail("no se pudo abrir la grabación"))
    }

    /// Graba solo esa salida, sin importar qué más suene.
    pub fn listen_output(&mut self, index: u32) -> Result<Stream> {
        let mut stream = self.record()?;
        stream.set_monitor_stream(index).map_err(fail)?;
        start(&mut stream, None)?;
        Ok(stream)
    }

    /// Sin `id`, el micrófono que el sistema tenga elegido.
    pub fn listen_microphone(&mut self, id: Option<&str>) -> Result<Stream> {
        let mut stream = self.record()?;
        start(&mut stream, id.or(Some("@DEFAULT_SOURCE@")))?;
        Ok(stream)
    }
}

fn start(stream: &mut Stream, device: Option<&str>) -> Result<()> {
    let pieces = BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: PIECE,
    };
    stream.connect_record(device, Some(&pieces), StreamFlags::ADJUST_LATENCY).map_err(fail)
}

fn identity(p: &Proplist) -> Output {
    let get = |k: &str| p.get_str(k).filter(|v| !v.is_empty());
    Output {
        pid: get("application.process.id").or_else(|| get("pipewire.sec.pid")).and_then(|v| v.parse().ok()),
        binary: get("application.process.binary"),
        app: get("application.name"),
        id: get("pipewire.access.portal.app_id").or_else(|| get("application.id")),
        // Los avisos del escritorio no son una app.
        notice: get("event.id").is_some() || get("media.role").is_some_and(|r| r.eq_ignore_ascii_case("event")),
        ..Output::default()
    }
}

/// Lo que llegó desde la última vez. `None` si la grabación terminó.
pub fn read(stream: &mut Stream) -> Option<Vec<f32>> {
    match stream.get_state() {
        StreamState::Failed | StreamState::Terminated => return None,
        StreamState::Ready => {}
        _ => return Some(vec![]),
    }
    let mut pcm = vec![];
    loop {
        match stream.peek().ok()? {
            PeekResult::Empty => return Some(pcm),
            PeekResult::Hole(bytes) => pcm.resize(pcm.len() + bytes / 4, 0.0),
            PeekResult::Data(data) => pcm.extend(data.as_chunks::<4>().0.iter().map(|b| f32::from_ne_bytes(*b))),
        }
        stream.discard().ok()?;
    }
}
