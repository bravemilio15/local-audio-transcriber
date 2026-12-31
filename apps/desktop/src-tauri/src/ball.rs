//! La bolita flotante y su panel.
//!
//! Son dos ventanas: la bolita, que nunca toma el teclado, y el panel, que solo existe cuando
//! hace falta. Un hilo mueve la bolita y decide cuándo deja pasar los clics a lo que hay debajo.
//! Las medidas son físicas salvo que se diga lo contrario.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use application::{Ball, TranscriptRepository};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::state::AppState;

pub const BALL: &str = "bolita";
pub const PANEL: &str = "panel";

/// Ventana de la bolita y su centro, en unidades lógicas. Sobra espacio para las ondas y la hora.
const WINDOW: (f64, f64) = (164.0, 152.0);
pub const CENTER: (f64, f64) = (82.0, 62.0);
const RADIUS: f64 = 28.0;
/// En Linux la bolita solo siente el cursor hasta esta distancia de su centro.
#[cfg(target_os = "linux")]
pub const REACH: f64 = RADIUS + 6.0;
/// Distancia al borde cuando está pegada, y desde dónde se pega.
const MARGIN: f64 = 12.0;
const SNAP: f64 = 70.0;
/// Pegada a la pared, su centro queda a esta distancia; con el cursor encima sale hasta `OUT` más.
const STUCK: f64 = 14.0;
const OUT: f64 = 13.0;
/// Más lejos que esto se desprende, y hasta aquí salta con un clic.
const BREAKS: f64 = RADIUS * 1.92;
const FREE: f64 = RADIUS * 2.24;
/// Se pega si la lanzan contra un lado a esta velocidad, en unidades lógicas por segundo.
const THROWN: f64 = 700.0;
const PANEL_WIDTH: f64 = 356.0;
/// Espacio del panel para su sombra.
const SHADOW: f64 = 24.0;
/// Quieta en un borde este tiempo, se esconde a medias.
const HIDE_AFTER: Duration = Duration::from_millis(2500);
/// El panel cerrado se descarta para liberar su memoria.
const FORGET_PANEL: Duration = Duration::from_secs(60);

pub type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: f64,
    pub y: f64,
    w: f64,
    h: f64,
    scale: f64,
}

impl Screen {
    fn has(&self, p: Point) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }

    /// El punto más cercano donde la bolita se ve entera.
    fn inside(&self, p: Point) -> Point {
        let gap = (RADIUS + MARGIN) * self.scale;
        // Debajo queda lugar para la hora.
        let below = gap + 26.0 * self.scale;
        (
            p.0.clamp(self.x + gap, (self.x + self.w - gap).max(self.x + gap)),
            p.1.clamp(self.y + gap, (self.y + self.h - below).max(self.y + gap)),
        )
    }

    /// Cerca de un lado se pega; en otro lugar se queda donde la dejan.
    fn settle(&self, p: Point) -> Point {
        let near = (RADIUS + SNAP) * self.scale;
        let x = if p.0 - self.x < near {
            self.x
        } else if self.x + self.w - p.0 < near {
            self.x + self.w
        } else {
            p.0
        };
        self.inside((x, p.1))
    }

    /// La pared de ese lado (-1 o 1), si detrás no hay otra pantalla.
    fn wall(&self, side: f64, y: f64, all: &[Screen]) -> Option<f64> {
        let x = if side < 0.0 { self.x } else { self.x + self.w };
        (!all.iter().any(|s| s.has((x + side * 20.0, y)))).then_some(x)
    }

    /// El lado junto al que descansa, para asomar solo la mitad.
    fn edge(&self, p: Point, all: &[Screen]) -> Option<f64> {
        let gap = (RADIUS + MARGIN) * self.scale;
        let side = if (p.0 - self.x - gap).abs() < 1.0 {
            -1.0
        } else if (self.x + self.w - gap - p.0).abs() < 1.0 {
            1.0
        } else {
            return None;
        };
        self.wall(side, p.1, all)
    }

    /// El lado contra el que la estampan: lanzada hacia él, o empujada hasta tocarlo.
    fn hit(&self, p: Point, speed: f64, all: &[Screen]) -> Option<f64> {
        let side = if p.0 < self.x + self.w / 2.0 { -1.0 } else { 1.0 };
        let d = if side < 0.0 { p.0 - self.x } else { self.x + self.w - p.0 } / self.scale;
        let hit = d <= RADIUS || (d < RADIUS + 90.0 && speed * side > THROWN);
        (hit && self.wall(side, p.1, all).is_some()).then_some(side)
    }
}

fn screen_of(p: Point, all: &[Screen]) -> Option<Screen> {
    let distance = |s: &Screen| {
        let (dx, dy) = ((s.x - p.0).max(p.0 - s.x - s.w).max(0.0), (s.y - p.1).max(p.1 - s.y - s.h).max(0.0));
        dx * dx + dy * dy
    };
    all.iter().copied().min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

fn screens(app: &AppHandle) -> Vec<Screen> {
    let all = app.available_monitors().unwrap_or_default();
    all.iter()
        .map(|m| {
            // Sin contar la barra de tareas.
            let a = m.work_area();
            #[cfg(target_os = "linux")]
            if crate::place::layered() {
                let k = m.scale_factor();
                return Screen {
                    x: a.position.x as f64 / k,
                    y: a.position.y as f64 / k,
                    w: a.size.width as f64 / k,
                    h: a.size.height as f64 / k,
                    scale: 1.0,
                };
            }
            Screen {
                x: a.position.x as f64,
                y: a.position.y as f64,
                w: a.size.width as f64,
                h: a.size.height as f64,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

/// Lo que el panel debe mostrar. Lo decide la bolita, que es la que conoce el estado.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    mode: String,
    session: Option<i64>,
    detail: String,
}

/// La pared a la que está pegada, o de la que se acaba de desprender.
struct Wall {
    side: f64,
    /// Va hacia ella; al tocarla queda pegada.
    coming: bool,
    stuck: bool,
    /// Cuánto se acercó el cursor, de 0 a 1.
    near: f64,
    /// Le dieron clic: está saliendo.
    leaving: bool,
    since: Instant,
}

impl Wall {
    fn new(side: f64, stuck: bool) -> Self {
        Self {
            side,
            coming: !stuck,
            stuck,
            near: 0.0,
            leaving: false,
            since: Instant::now(),
        }
    }
}

#[derive(Default)]
struct Inner {
    screens: Vec<Screen>,
    /// Centro de la bolita, y hacia dónde va.
    at: Point,
    to: Point,
    placed: bool,
    /// Punto de la bolita del que la llevan.
    held: Option<Point>,
    hover: bool,
    hidden: bool,
    speed: Point,
    wall: Option<Wall>,
    /// Oculta hasta que se vuelva a abrir la app.
    away: bool,
    /// En reposo: puede esconderse.
    idle: bool,
    calm_since: Option<Instant>,
    open: bool,
    /// El panel ya dibujó su contenido.
    ready: bool,
    height: f64,
    view: View,
    closed: Option<Instant>,
}

#[derive(Default)]
pub struct Floating(Mutex<Inner>);

#[derive(Clone, Serialize)]
struct Look {
    hover: bool,
    held: bool,
    hidden: bool,
    stuck: bool,
}

/// Lo que cambia en cada cuadro, en unidades lógicas.
#[derive(Clone, Serialize)]
struct Motion {
    x: f64,
    y: f64,
    wall: Option<WallView>,
}

#[derive(Clone, Serialize)]
struct WallView {
    /// Del centro de la bolita a la pared.
    d: f64,
    near: f64,
    stuck: bool,
    side: f64,
}

fn state(app: &AppHandle) -> std::sync::MutexGuard<'_, Inner> {
    app.state::<AppState>().inner().floating.0.lock().unwrap_or_else(|e| e.into_inner())
}

fn build(app: &AppHandle, label: &'static str, size: (f64, f64)) -> tauri::Result<()> {
    let private = app.state::<AppState>().settings().ball_private;
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title(if label == BALL {
            "Transcriptor local: bolita"
        } else {
            "Transcriptor local: panel"
        })
        .inner_size(size.0, size.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .content_protected(private)
        .focused(false)
        // La bolita no le quita el teclado al juego ni a lo que se esté escribiendo.
        .focusable(label == PANEL)
        .visible(false)
        .build()?;
    #[cfg(target_os = "linux")]
    {
        let _ = window;
        crate::place::dress(app, label, size);
    }
    #[cfg(not(target_os = "linux"))]
    if label == BALL {
        window.set_ignore_cursor_events(true)?;
    }
    Ok(())
}

fn window_corner(center: Point, scale: f64) -> Point {
    (center.0 - CENTER.0 * scale, center.1 - CENTER.1 * scale)
}

/// `held`: la llevan en la mano.
fn put(app: &AppHandle, label: &'static str, corner: Point, _screen: Screen, _held: bool) {
    #[cfg(target_os = "linux")]
    if crate::place::layered() {
        return crate::place::put(app, label, corner, _screen, _held);
    }
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.set_position(PhysicalPosition::new(corner.0.round() as i32, corner.1.round() as i32));
    }
}

fn look(app: &AppHandle, s: &Inner) {
    let look = Look {
        hover: s.hover,
        held: s.held.is_some(),
        hidden: s.hidden,
        stuck: s.wall.as_ref().is_some_and(|w| w.stuck),
    };
    let _ = app.emit_to(BALL, "look", look);
}

/// Dónde se quedó, y si estaba pegada a la pared.
fn saved_place(app: &AppHandle) -> Option<(Point, bool)> {
    let text = app.state::<AppState>().library().ok()?.repo.setting("ball").ok()??;
    let mut parts = text.split(',');
    let place = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((place, parts.next().is_some()))
}

fn save_place(app: &AppHandle) {
    let (at, stuck) = {
        let s = state(app);
        (s.to, s.wall.as_ref().is_some_and(|w| w.coming || (w.stuck && !w.leaving)))
    };
    if let Ok(l) = app.state::<AppState>().library() {
        let _ = l.repo.set_setting("ball", &format!("{},{}{}", at.0, at.1, if stuck { ",pegada" } else { "" }));
    }
}

/// Un paso del movimiento. Devuelve cuánto esperar hasta el siguiente.
fn step(app: &AppHandle, dt: f64) -> Duration {
    let slow = Duration::from_millis(40);
    let Some(_window) = app.get_webview_window(BALL) else { return slow };
    #[cfg(not(target_os = "linux"))]
    let cursor = app.cursor_position().ok().map(|p| (p.x, p.y));
    let mut guard = state(app);
    let s = &mut *guard;
    #[cfg(target_os = "linux")]
    let cursor = crate::place::cursor(s.held.is_some());
    let Some(screen) = screen_of(s.at, &s.screens) else { return slow };
    let stuck = |s: &Inner| s.wall.as_ref().is_some_and(|w| w.stuck);
    let before = (s.hover, s.held.is_some(), s.hidden, stuck(s));

    if let (Some(c), Some(grip)) = (cursor, s.held) {
        s.to = (c.0 - grip.0, c.1 - grip.1);
    }
    let away = cursor.map_or(f64::MAX, |c| (c.0 - s.at.0).hypot(c.1 - s.at.1) / screen.scale);
    s.hover = s.held.is_some() || away < RADIUS + if s.hover { 8.0 } else { 3.0 };

    // Pegada a la pared, sale poco a poco hacia el cursor que se acerca.
    let mut warming = false;
    if let Some(w) = &mut s.wall {
        let wanted = if !w.stuck {
            0.0
        } else if s.held.is_some() || w.leaving {
            1.0
        } else {
            (1.0 - (away - 26.0) / 130.0).clamp(0.0, 1.0)
        };
        warming = (wanted - w.near).abs() > 0.005;
        w.near = if warming {
            w.near + (wanted - w.near) * (1.0 - (-dt * 6.0).exp())
        } else {
            wanted
        };
        if (w.stuck || w.coming) && s.held.is_none() {
            let d = if w.leaving { FREE } else { STUCK + OUT * w.near };
            let x = if w.side < 0.0 { screen.x } else { screen.x + screen.w };
            s.to.0 = x - w.side * d * screen.scale;
        }
    }

    let calm = s.idle && !s.open && !s.hover && s.wall.is_none();
    if !calm {
        s.calm_since = None;
        if s.hidden {
            s.hidden = false;
            s.to = screen.inside(s.to);
        }
    } else if !s.hidden {
        let since = *s.calm_since.get_or_insert_with(Instant::now);
        if since.elapsed() > HIDE_AFTER
            && let Some(edge) = screen.edge(s.to, &s.screens)
        {
            s.hidden = true;
            s.to.0 = edge;
        }
    }

    // Sigue a la mano casi pegada; al soltarla llega suave. La pared la retiene un poco.
    let rate = match (s.held.is_some(), before.3) {
        (true, false) => 26.0,
        (true, true) => 9.0,
        (false, false) => 10.0,
        (false, true) => 6.0,
    };
    let k = 1.0 - (-dt * rate).exp();
    let (dx, dy) = (s.to.0 - s.at.0, s.to.1 - s.at.1);
    let moving = dx.abs() > 0.4 || dy.abs() > 0.4;
    let arrived = !moving && s.at != s.to;
    if moving {
        s.at = (s.at.0 + dx * k, s.at.1 + dy * k);
        s.speed = (dx * k / dt / screen.scale, dy * k / dt / screen.scale);
    } else {
        s.at = s.to;
        s.speed = (0.0, 0.0);
    }

    let mut loose = false;
    let mut forget = false;
    let wall = s.wall.as_mut().map(|w| {
        let x = if w.side < 0.0 { screen.x } else { screen.x + screen.w };
        let d = (x - s.at.0) * w.side / screen.scale;
        if w.coming && d <= STUCK + 6.0 {
            (w.coming, w.stuck) = (false, true);
        } else if w.stuck && d > BREAKS {
            // Se desprende como una gota.
            (w.stuck, w.leaving, w.since) = (false, false, Instant::now());
            loose = true;
        }
        forget = !w.stuck && !w.coming && w.since.elapsed() > Duration::from_millis(700);
        WallView {
            d,
            near: w.near,
            stuck: w.stuck,
            side: w.side,
        }
    });
    if forget {
        s.wall = None;
    }
    if moving || arrived {
        put(app, BALL, window_corner(s.at, screen.scale), screen, s.held.is_some());
    }
    if moving || arrived || warming || forget {
        let wall = wall.filter(|_| !forget);
        let _ = app.emit_to(
            BALL,
            "motion",
            Motion {
                x: s.speed.0,
                y: s.speed.1,
                wall,
            },
        );
    }
    let now = (s.hover, s.held.is_some(), s.hidden, stuck(s));
    if now != before {
        #[cfg(not(target_os = "linux"))]
        if now.0 != before.0 {
            let _ = _window.set_ignore_cursor_events(!now.0);
        }
        look(app, s);
    }
    let busy = moving || warming || now.1 || s.wall.as_ref().is_some_and(|w| !w.stuck);
    // El panel tarda en abrirse la primera vez: se prepara al acercar el cursor.
    let prepare = now.0 && !before.0 && app.get_webview_window(PANEL).is_none();
    let settled = loose && !now.1;
    drop(guard);
    if settled {
        save_place(app);
    }
    if prepare {
        let _ = build(app, PANEL, (PANEL_WIDTH, 200.0));
    }
    if busy { Duration::from_millis(7) } else { slow }
}

/// Crea o quita la bolita según los ajustes.
fn keep(app: &AppHandle) {
    let app_state = app.state::<AppState>();
    let wanted = match app_state.settings().ball {
        Ball::Always => true,
        Ball::Recording => app_state.busy() || !state(app).idle,
        Ball::Off => false,
    } && app_state.library().is_ok()
        && !state(app).away;
    let window = app.get_webview_window(BALL);
    if !wanted {
        for label in [BALL, PANEL] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.destroy();
            }
        }
        let mut s = state(app);
        (s.open, s.ready, s.placed, s.hidden, s.wall) = (false, false, false, false, None);
        return;
    }
    if window.is_none() {
        state(app).idle = true;
        if let Err(e) = build(app, BALL, WINDOW) {
            eprintln!("no se pudo abrir la bolita: {e}");
        }
    }
    let found = screens(app);
    let mut s = state(app);
    if found.is_empty() {
        return;
    }
    // Se conectó o quitó una pantalla, o cambió su escala: vuelve a un lugar visible.
    if s.placed && found != s.screens {
        s.hidden = false;
        s.wall = None;
        s.to = screen_of(s.to, &found).unwrap().inside(s.to);
    }
    s.screens = found;
    if !s.placed {
        let first = s.screens[0];
        let (place, stuck) = saved_place(app).unwrap_or(((first.x + first.w, first.y + first.h * 0.72), false));
        let screen = screen_of(place, &s.screens).unwrap();
        s.at = screen.settle(place);
        if stuck && let Some(side) = screen.hit(place, 0.0, &s.screens) {
            s.at.0 = place.0;
            s.wall = Some(Wall::new(side, true));
        }
        s.to = s.at;
        s.speed = (0.0, 0.0);
        s.placed = true;
        s.hover = false;
        let screen = screen_of(s.at, &s.screens).unwrap();
        put(app, BALL, window_corner(s.at, screen.scale), screen, false);
    }
    let forget = !s.open && !s.hover && s.closed.is_none_or(|t| t.elapsed() > FORGET_PANEL);
    if forget && let Some(w) = app.get_webview_window(PANEL) {
        s.ready = false;
        drop(s);
        let _ = w.destroy();
    }
}

pub fn run(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut last, mut kept) = (Instant::now(), None::<Instant>);
        loop {
            if kept.is_none_or(|t| t.elapsed() > Duration::from_millis(1000)) {
                keep(&app);
                kept = Some(Instant::now());
            }
            let dt = last.elapsed().as_secs_f64().clamp(0.001, 0.05);
            last = Instant::now();
            std::thread::sleep(step(&app, dt));
        }
    });
}

/// La página ya dibujó la bolita: se muestra sin un parpadeo en blanco.
#[tauri::command(async)]
pub fn ball_ready(app: AppHandle) {
    if let Some(w) = app.get_webview_window(BALL) {
        let _ = w.show();
    }
    look(&app, &state(&app));
}

/// La bolita avisa si está en reposo, para saber si puede esconderse.
#[tauri::command(async)]
pub fn ball_idle(app: AppHandle, idle: bool) {
    state(&app).idle = idle;
}

/// `x` e `y`: de qué punto la agarran, desde su centro y en unidades lógicas.
#[tauri::command(async)]
pub fn ball_grab(app: AppHandle, x: f64, y: f64) {
    close(&app);
    let mut s = state(&app);
    let scale = screen_of(s.at, &s.screens).map_or(1.0, |m| m.scale);
    s.held = Some((x * scale, y * scale));
    if s.wall.as_ref().is_some_and(|w| w.coming) {
        s.wall = None;
    }
    look(&app, &s);
}

/// `speed`: a qué velocidad la soltaron, hacia la derecha, en unidades lógicas por segundo.
#[tauri::command(async)]
pub fn ball_drop(app: AppHandle, speed: f64) {
    // En Linux la página no sabe dónde está en la pantalla.
    #[cfg(target_os = "linux")]
    let speed = {
        let _ = speed;
        crate::place::thrown()
    };
    {
        let mut s = state(&app);
        let Some(_grip) = s.held.take() else { return };
        #[cfg(target_os = "linux")]
        if let Some(c) = crate::place::cursor(true) {
            s.to = (c.0 - _grip.0, c.1 - _grip.1);
        }
        if let Some(screen) = screen_of(s.to, &s.screens) {
            if s.wall.as_ref().is_some_and(|w| w.stuck) {
                // No la jalaron lo suficiente: vuelve a la pared.
                s.to = (s.to.0, screen.inside(s.to).1);
            } else if let Some(side) = screen.hit(s.to, speed, &s.screens) {
                s.wall = Some(Wall::new(side, false));
                let wall = if side < 0.0 { screen.x } else { screen.x + screen.w };
                s.to = (wall - side * STUCK * screen.scale, screen.inside(s.to).1);
            } else {
                s.wall = None;
                s.to = screen.settle(s.to);
            }
        }
        // En la mano seguía en la pantalla de la que salió; ahora puede cambiar a la que la soltaron.
        #[cfg(target_os = "linux")]
        if let Some(screen) = screen_of(s.at, &s.screens) {
            put(&app, BALL, window_corner(s.at, screen.scale), screen, false);
        }
        look(&app, &s);
    }
    save_place(&app);
}

/// Despega la bolita de la pared.
#[tauri::command(async)]
pub fn ball_free(app: AppHandle) {
    if let Some(w) = &mut state(&app).wall {
        w.leaving = w.stuck;
    }
}

/// La pega a la pared más cercana que no lleve a otra pantalla.
#[tauri::command(async)]
pub fn ball_stick(app: AppHandle) {
    close(&app);
    {
        let mut s = state(&app);
        let Some(screen) = screen_of(s.to, &s.screens) else { return };
        let near = if s.to.0 < screen.x + screen.w / 2.0 { -1.0 } else { 1.0 };
        let Some(side) = [near, -near].into_iter().find(|side| screen.wall(*side, s.to.1, &s.screens).is_some()) else {
            return;
        };
        s.hidden = false;
        s.wall = Some(Wall::new(side, false));
        look(&app, &s);
    }
    save_place(&app);
}

/// La quita hasta que la persona vuelva a abrir la app.
#[tauri::command(async)]
pub fn ball_hide(app: AppHandle) {
    close(&app);
    state(&app).away = true;
    keep(&app);
    crate::tray::update(&app);
}

/// Si estaba oculta por ahora, vuelve. Devuelve si lo estaba.
pub fn back(app: &AppHandle) -> bool {
    std::mem::take(&mut state(app).away)
}

pub fn away(app: &AppHandle) -> bool {
    state(app).away
}

#[tauri::command(async)]
pub fn ball_click(app: AppHandle, view: View) {
    {
        let mut s = state(&app);
        // Ese mismo clic pudo cerrar el panel al quitarle el foco.
        let same = s.view.mode == view.mode;
        if (s.open && same) || (same && s.closed.is_some_and(|t| t.elapsed() < Duration::from_millis(250))) {
            drop(s);
            return close(&app);
        }
        s.open = true;
        s.view = view.clone();
    }
    if app.get_webview_window(PANEL).is_none() {
        let _ = build(&app, PANEL, (PANEL_WIDTH, 200.0));
    }
    let _ = app.emit_to(PANEL, "view", view);
    show(&app);
}

#[tauri::command(async)]
pub fn panel_view(app: AppHandle) -> View {
    state(&app).view.clone()
}

/// El panel dice cuánto mide su contenido, en unidades lógicas.
#[tauri::command(async)]
pub fn panel_height(app: AppHandle, height: f64) {
    {
        let mut s = state(&app);
        s.height = height.clamp(40.0, 900.0);
        s.ready = true;
    }
    show(&app);
}

#[tauri::command(async)]
pub fn panel_close(app: AppHandle) {
    close(&app);
}

pub fn close(app: &AppHandle) {
    let mut s = state(app);
    if s.open {
        s.open = false;
        s.closed = Some(Instant::now());
        drop(s);
        if let Some(w) = app.get_webview_window(PANEL) {
            let _ = w.hide();
        }
        #[cfg(target_os = "linux")]
        crate::place::curtain(app, false);
        let _ = app.emit_to(BALL, "panel", false);
    }
}

/// Al lado de la bolita, hacia el centro de la pantalla, y siempre completo.
fn panel_corner(ball: Point, height: f64, m: Screen) -> Point {
    let (w, h) = (PANEL_WIDTH * m.scale, height * m.scale);
    let gap = (RADIUS + 18.0 - SHADOW) * m.scale;
    let x = if ball.0 < m.x + m.w / 2.0 { ball.0 + gap } else { ball.0 - gap - w };
    let y = (ball.1 - h / 2.0).clamp(m.y, (m.y + m.h - h).max(m.y));
    (x, y)
}

fn show(app: &AppHandle) {
    let Some(w) = app.get_webview_window(PANEL) else { return };
    let (corner, height, screen) = {
        let s = state(app);
        let Some(m) = screen_of(s.to, &s.screens) else { return };
        if !s.open || !s.ready {
            return;
        }
        let height = s.height + SHADOW * 2.0;
        (panel_corner(m.inside(s.to), height, m), height, m)
    };
    put(app, PANEL, corner, screen, false);
    #[cfg(target_os = "linux")]
    crate::place::resize(app, PANEL, (PANEL_WIDTH, height));
    #[cfg(not(target_os = "linux"))]
    let _ = w.set_size(tauri::LogicalSize::new(PANEL_WIDTH, height));
    if !w.is_visible().unwrap_or(false) {
        #[cfg(target_os = "linux")]
        crate::place::curtain(app, true);
        let _ = w.show();
        let _ = w.set_focus();
        // La primera vez, X11 puede ignorarlo porque la ventana aún no aparece. Sin haber tenido el
        // foco no lo pierde, y un clic afuera no cerraría el panel.
        #[cfg(target_os = "linux")]
        if !crate::place::layered() {
            let w = w.clone();
            std::thread::spawn(move || {
                for _ in 0..10 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if !w.is_visible().unwrap_or(false) || w.is_focused().unwrap_or(true) {
                        break;
                    }
                    let _ = w.set_focus();
                }
            });
        }
        let _ = app.emit_to(BALL, "panel", true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Screen = Screen {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1032.0,
        scale: 1.0,
    };
    const RIGHT: Screen = Screen {
        x: 1920.0,
        y: 0.0,
        w: 2560.0,
        h: 1392.0,
        scale: 1.25,
    };

    #[test]
    fn se_pega_solo_cerca_de_un_lado() {
        assert_eq!(LEFT.settle((60.0, 500.0)), (40.0, 500.0));
        assert_eq!(LEFT.settle((1850.0, 500.0)), (1880.0, 500.0));
        assert_eq!(LEFT.settle((800.0, 500.0)), (800.0, 500.0));
        // Nunca queda fuera, ni debajo de la barra de tareas.
        assert_eq!(LEFT.settle((800.0, 5000.0)), (800.0, 1032.0 - 66.0));
        assert_eq!(LEFT.settle((-300.0, -300.0)), (40.0, 40.0));
    }

    #[test]
    fn no_se_esconde_hacia_otra_pantalla() {
        let both = [LEFT, RIGHT];
        assert_eq!(LEFT.edge((40.0, 500.0), &both), Some(0.0));
        assert_eq!(LEFT.edge((1880.0, 500.0), &both), None);
        assert_eq!(LEFT.edge((1880.0, 500.0), &[LEFT]), Some(1920.0));
        assert_eq!(LEFT.edge((800.0, 500.0), &both), None);
        assert_eq!(RIGHT.edge((4480.0 - 50.0, 500.0), &both), Some(4480.0));
    }

    #[test]
    fn se_estampa_solo_si_la_lanzan_o_la_empujan() {
        let one = [LEFT];
        assert_eq!(LEFT.hit((100.0, 500.0), -1500.0, &one), Some(-1.0));
        assert_eq!(LEFT.hit((100.0, 500.0), -200.0, &one), None, "llevada despacio, se queda al lado");
        assert_eq!(LEFT.hit((100.0, 500.0), 1500.0, &one), None, "la lanzan hacia el otro lado");
        assert_eq!(LEFT.hit((1900.0, 500.0), 0.0, &one), Some(1.0));
        assert_eq!(LEFT.hit((1900.0, 500.0), 5000.0, &[LEFT, RIGHT]), None, "ahí sigue la otra pantalla");
        assert_eq!(RIGHT.hit((4480.0 - 30.0, 500.0), 0.0, &[LEFT, RIGHT]), Some(1.0));
    }

    #[test]
    fn elige_la_pantalla_mas_cercana() {
        assert_eq!(screen_of((3000.0, 100.0), &[LEFT, RIGHT]), Some(RIGHT));
        assert_eq!(screen_of((-500.0, 100.0), &[RIGHT, LEFT]), Some(LEFT));
        assert_eq!(screen_of((0.0, 0.0), &[]), None);
    }

    #[test]
    fn el_panel_cabe_siempre() {
        for m in [LEFT, RIGHT] {
            for x in [m.x + 50.0, m.x + 900.0, m.x + m.w - 50.0] {
                for y in [m.y + 50.0, m.y + m.h - 80.0] {
                    let (px, py) = panel_corner((x, y), 390.0, m);
                    assert!(px >= m.x && px + PANEL_WIDTH * m.scale <= m.x + m.w, "{px}");
                    assert!(py >= m.y && py + 390.0 * m.scale <= m.y + m.h, "{py}");
                }
            }
        }
    }
}
