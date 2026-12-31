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
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::state::AppState;

pub const BALL: &str = "bolita";
pub const PANEL: &str = "panel";

/// Ventana de la bolita y su centro, en unidades lógicas. Sobra espacio para las ondas y la hora.
const WINDOW: (f64, f64) = (132.0, 152.0);
const CENTER: (f64, f64) = (66.0, 62.0);
const RADIUS: f64 = 28.0;
/// Distancia al borde cuando está pegada, y desde dónde se pega.
const MARGIN: f64 = 12.0;
const SNAP: f64 = 70.0;
const PANEL_WIDTH: f64 = 356.0;
/// Espacio del panel para su sombra.
const SHADOW: f64 = 24.0;
/// Quieta en un borde este tiempo, se esconde a medias.
const HIDE_AFTER: Duration = Duration::from_millis(2500);
/// El panel cerrado se descarta para liberar su memoria.
const FORGET_PANEL: Duration = Duration::from_secs(60);

type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    x: f64,
    y: f64,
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

    /// El lado al que está pegada, si detrás no hay otra pantalla.
    fn edge(&self, p: Point, all: &[Screen]) -> Option<f64> {
        let gap = (RADIUS + MARGIN) * self.scale;
        let (left, right) = (self.x, self.x + self.w);
        let (edge, beyond) = if (p.0 - left - gap).abs() < 1.0 {
            (left, left - 20.0)
        } else if (right - gap - p.0).abs() < 1.0 {
            (right, right + 20.0)
        } else {
            return None;
        };
        (!all.iter().any(|s| s.has((beyond, p.1)))).then_some(edge)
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
    left: bool,
}

fn state(app: &AppHandle) -> std::sync::MutexGuard<'_, Inner> {
    app.state::<AppState>().inner().floating.0.lock().unwrap_or_else(|e| e.into_inner())
}

fn build(app: &AppHandle, label: &str, size: (f64, f64)) -> tauri::Result<()> {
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
    if label == BALL {
        window.set_ignore_cursor_events(true)?;
    }
    Ok(())
}

fn window_corner(center: Point, scale: f64) -> PhysicalPosition<i32> {
    PhysicalPosition::new((center.0 - CENTER.0 * scale).round() as i32, (center.1 - CENTER.1 * scale).round() as i32)
}

fn look(app: &AppHandle, s: &Inner) {
    let left = screen_of(s.at, &s.screens).is_some_and(|m| s.at.0 < m.x + m.w / 2.0);
    let look = Look {
        hover: s.hover,
        held: s.held.is_some(),
        hidden: s.hidden,
        left,
    };
    let _ = app.emit_to(BALL, "look", look);
}

fn saved_place(app: &AppHandle) -> Option<Point> {
    let text = app.state::<AppState>().library().ok()?.repo.setting("ball").ok()??;
    let (x, y) = text.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// Un paso del movimiento. Devuelve cuánto esperar hasta el siguiente.
fn step(app: &AppHandle, dt: f64) -> Duration {
    let slow = Duration::from_millis(40);
    let Some(window) = app.get_webview_window(BALL) else { return slow };
    let cursor = app.cursor_position().ok().map(|p| (p.x, p.y));
    let mut s = state(app);
    let Some(screen) = screen_of(s.at, &s.screens) else { return slow };
    let before = (s.hover, s.held.is_some(), s.hidden);

    if let (Some(c), Some(grip)) = (cursor, s.held) {
        s.to = (c.0 - grip.0, c.1 - grip.1);
    }
    if let Some(c) = cursor {
        let near = RADIUS * screen.scale + if s.hover { 8.0 } else { 3.0 } * screen.scale;
        s.hover = s.held.is_some() || (c.0 - s.at.0).hypot(c.1 - s.at.1) < near;
    }
    let calm = s.idle && !s.open && !s.hover;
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

    // Sigue a la mano casi pegada; al soltarla llega suave, sin rebote.
    let speed = if s.held.is_some() { 26.0 } else { 10.0 };
    let k = 1.0 - (-dt * speed).exp();
    let (dx, dy) = (s.to.0 - s.at.0, s.to.1 - s.at.1);
    let moving = dx.abs() > 0.4 || dy.abs() > 0.4;
    if moving {
        s.at = (s.at.0 + dx * k, s.at.1 + dy * k);
        let _ = window.set_position(window_corner(s.at, screen.scale));
        let _ = app.emit_to(BALL, "speed", (dx * k / dt / screen.scale, dy * k / dt / screen.scale));
    } else if s.at != s.to {
        s.at = s.to;
        let _ = window.set_position(window_corner(s.at, screen.scale));
        let _ = app.emit_to(BALL, "speed", (0.0, 0.0));
    }
    let now = (s.hover, s.held.is_some(), s.hidden);
    if now != before {
        if now.0 != before.0 {
            let _ = window.set_ignore_cursor_events(!now.0);
        }
        look(app, &s);
    }
    // El panel tarda en abrirse la primera vez: se prepara al acercar el cursor.
    let prepare = now.0 && !before.0 && app.get_webview_window(PANEL).is_none();
    drop(s);
    if prepare {
        let _ = build(app, PANEL, (PANEL_WIDTH, 200.0));
    }
    if moving || now.1 { Duration::from_millis(7) } else { slow }
}

/// Crea o quita la bolita según los ajustes.
fn keep(app: &AppHandle) {
    let app_state = app.state::<AppState>();
    let wanted = match app_state.settings().ball {
        Ball::Always => true,
        Ball::Recording => app_state.busy() || !state(app).idle,
        Ball::Off => false,
    } && app_state.library().is_ok();
    let window = app.get_webview_window(BALL);
    if !wanted {
        for label in [BALL, PANEL] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.destroy();
            }
        }
        let mut s = state(app);
        (s.open, s.ready, s.placed) = (false, false, false);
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
        s.to = screen_of(s.to, &found).unwrap().inside(s.to);
    }
    s.screens = found;
    if !s.placed {
        let first = s.screens[0];
        let place = saved_place(app).unwrap_or((first.x + first.w, first.y + first.h * 0.72));
        s.at = screen_of(place, &s.screens).unwrap().settle(place);
        s.to = s.at;
        s.placed = true;
        s.hover = false;
        if let Some(w) = app.get_webview_window(BALL) {
            let scale = screen_of(s.at, &s.screens).unwrap().scale;
            let _ = w.set_position(window_corner(s.at, scale));
        }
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
    look(&app, &s);
}

#[tauri::command(async)]
pub fn ball_drop(app: AppHandle) {
    let place = {
        let mut s = state(&app);
        if s.held.take().is_none() {
            return;
        }
        if let Some(screen) = screen_of(s.to, &s.screens) {
            s.to = screen.settle(s.to);
        }
        look(&app, &s);
        s.to
    };
    if let Ok(l) = app.state::<AppState>().library() {
        let _ = l.repo.set_setting("ball", &format!("{},{}", place.0, place.1));
    }
}

#[tauri::command(async)]
pub fn ball_click(app: AppHandle, view: View) {
    {
        let mut s = state(&app);
        // Ese mismo clic pudo cerrar el panel al quitarle el foco.
        if s.open || s.closed.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) {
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
    let (corner, height) = {
        let s = state(app);
        let Some(m) = screen_of(s.to, &s.screens) else { return };
        if !s.open || !s.ready {
            return;
        }
        let height = s.height + SHADOW * 2.0;
        (panel_corner(m.inside(s.to), height, m), height)
    };
    let _ = w.set_position(PhysicalPosition::new(corner.0.round() as i32, corner.1.round() as i32));
    let _ = w.set_size(LogicalSize::new(PANEL_WIDTH, height));
    if !w.is_visible().unwrap_or(false) {
        let _ = w.show();
        let _ = w.set_focus();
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
