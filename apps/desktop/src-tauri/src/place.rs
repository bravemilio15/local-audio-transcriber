//! La bolita y su panel en Linux: dónde se ponen y por dónde anda el cursor.
//!
//! En Wayland una ventana normal no puede elegir su lugar. Donde se puede (COSMIC, KDE, Sway) se
//! usan las capas con las que el escritorio hace sus propios paneles. En GNOME, que no las
//! tiene, la app corre sobre XWayland, donde sí puede moverse.
//!
//! Un programa tampoco ve el cursor fuera de sus ventanas: la bolita solo recibe el que pasa por
//! encima de ella, y con eso calcula dónde está en la pantalla.

use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::{c_int, c_void},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use gtk::{cairo, gdk, glib, prelude::*};
use tauri::{AppHandle, Manager};

use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebView, WebViewExt};

use crate::ball::{BALL, CENTER, PANEL, Point, REACH, Screen};

/// Lo que tarda el escritorio en mostrar la bolita en el lugar que se le pidió. El cursor llega
/// medido desde donde la bolita se ve, no desde donde ya va.
const LAG: Duration = Duration::from_millis(18);

/// Se decide antes de abrir la primera ventana.
pub fn choose_display() {
    let has = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
    let gnome = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase().contains("gnome");
    if gnome && has("WAYLAND_DISPLAY") && has("DISPLAY") && !has("GDK_BACKEND") {
        // SAFETY: todavía no hay otros hilos.
        unsafe { std::env::set_var("GDK_BACKEND", "x11") };
    }
}

/// `libgtk-layer-shell`, abierta al usarla: sin ella la app funciona igual, sin capas.
struct Layers {
    init: unsafe extern "C" fn(*mut c_void),
    layer: unsafe extern "C" fn(*mut c_void, c_int),
    anchor: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    margin: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    monitor: unsafe extern "C" fn(*mut c_void, *mut c_void),
    zone: unsafe extern "C" fn(*mut c_void, c_int),
    keyboard: unsafe extern "C" fn(*mut c_void, c_int),
}

const LEFT: c_int = 0;
const TOP: c_int = 2;
const EDGES: [c_int; 4] = [0, 1, 2, 3];
/// Sobre las ventanas, y sobre todo, incluso un juego a pantalla completa.
const ABOVE_WINDOWS: c_int = 2;
const ABOVE_ALL: c_int = 3;

/// Solo desde el hilo de la ventana.
fn layers() -> Option<&'static Layers> {
    static FOUND: OnceLock<Option<Layers>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // SAFETY: los tipos son los de gtk-layer-shell.h, estables desde la 0.6.
            unsafe {
                let lib = libloading::Library::new("libgtk-layer-shell.so.0").ok()?;
                let supported: libloading::Symbol<unsafe extern "C" fn() -> c_int> = lib.get(b"gtk_layer_is_supported\0").ok()?;
                if supported() == 0 {
                    return None;
                }
                let found = Layers {
                    init: *lib.get(b"gtk_layer_init_for_window\0").ok()?,
                    layer: *lib.get(b"gtk_layer_set_layer\0").ok()?,
                    anchor: *lib.get(b"gtk_layer_set_anchor\0").ok()?,
                    margin: *lib.get(b"gtk_layer_set_margin\0").ok()?,
                    monitor: *lib.get(b"gtk_layer_set_monitor\0").ok()?,
                    zone: *lib.get(b"gtk_layer_set_exclusive_zone\0").ok()?,
                    keyboard: *lib.get(b"gtk_layer_set_keyboard_mode\0").ok()?,
                };
                // Queda abierta mientras viva la app.
                std::mem::forget(lib);
                Some(found)
            }
        })
        .as_ref()
}

#[derive(Default)]
struct Tracked {
    layered: bool,
    /// Esquina de la ventana de la bolita, con la hora en que se pidió cada lugar.
    corners: VecDeque<(Instant, Point)>,
    /// La esquina cuando apretaron el botón, que no cambia hasta que lo sueltan.
    pressed: Option<Point>,
    /// Pantalla a la que pertenece la capa.
    screen: Option<Screen>,
    cursor: Point,
    inside: bool,
    /// Últimos pasos del cursor: al soltar la bolita dicen si la lanzaron.
    trail: VecDeque<(Instant, f64)>,
    thrown: f64,
}

static TRACKED: Mutex<Option<Tracked>> = Mutex::new(None);

fn tracked<T>(work: impl FnOnce(&mut Tracked) -> T) -> T {
    work(TRACKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// Con capas todo se mide en unidades lógicas, porque cada pantalla tiene su escala.
pub fn layered() -> bool {
    tracked(|t| t.layered)
}

/// Pregunta una vez si el escritorio tiene capas. Desde el hilo de la ventana.
pub fn detect() {
    let found = layers().is_some();
    tracked(|t| t.layered = found);
}

/// Dónde está el cursor, si anda sobre la bolita o la lleva agarrada.
pub fn cursor(held: bool) -> Option<Point> {
    tracked(|t| (held || t.inside).then_some(t.cursor))
}

/// A qué velocidad la soltaron, hacia la derecha, por segundo.
pub fn thrown() -> f64 {
    tracked(|t| t.thrown)
}

fn speed(trail: &VecDeque<(Instant, f64)>, now: Instant) -> f64 {
    let last: Vec<_> = trail.iter().filter(|s| now.duration_since(s.0) < Duration::from_millis(150)).collect();
    let (Some(first), Some(end)) = (last.first(), last.last()) else { return 0.0 };
    let time = end.0.duration_since(first.0).as_secs_f64();
    // Si la mano se detuvo antes de soltarla, no la lanzó.
    if time <= 0.0 || now.duration_since(end.0) > Duration::from_millis(100) {
        return 0.0;
    }
    (end.1 - first.1) / time
}

/// Dónde se veía la bolita cuando el cursor se midió.
fn corner_seen(corners: &VecDeque<(Instant, Point)>, now: Instant) -> Option<Point> {
    let old = corners.iter().rev().find(|c| now.duration_since(c.0) >= LAG);
    old.or(corners.front()).map(|c| c.1)
}

/// Prepara la ventana recién creada y todavía oculta.
pub fn dress(app: &AppHandle, label: &'static str, size: (f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(window) = handle.get_webview_window(label) else { return };
        let Ok(gtk) = window.gtk_window() else { return };
        gtk.set_size_request(size.0 as i32, size.1 as i32);
        // Si no, el borde de la ventana se queda con el cursor para cambiarle el tamaño.
        gtk.set_resizable(false);
        if let Some(l) = layers() {
            let w = gtk.as_ptr().cast();
            // SAFETY: la ventana existe y este es el hilo de GTK.
            unsafe {
                (l.init)(w);
                (l.layer)(w, ABOVE_ALL);
                (l.anchor)(w, LEFT, 1);
                (l.anchor)(w, TOP, 1);
                // Los márgenes cuentan desde el borde de la pantalla, no desde la barra del escritorio.
                (l.zone)(w, -1);
                (l.keyboard)(w, if label == PANEL { 2 } else { 0 });
            }
        }
        if label != BALL {
            return;
        }
        tracked(|t| {
            (t.inside, t.screen) = (false, None);
            t.corners.clear();
        });
        // Solo el círculo recibe el cursor; lo demás pasa a lo que haya debajo.
        let shape = |w: &gtk::ApplicationWindow| w.input_shape_combine_region(Some(&circle()));
        gtk.connect_realize(shape);
        shape(&gtk);
        // Se borra después de que la página dibuje: si no dibujara, dejaría de moverse.
        gtk.connect_local("draw", true, |args| {
            if MIRROR.with_borrow(|m| m.away)
                && let Ok(c) = args[1].get::<cairo::Context>()
            {
                c.set_operator(cairo::Operator::Clear);
                let _ = c.paint();
            }
            Some(false.to_value())
        });
        let _ = window.with_webview(|v| {
            watch(v.inner().upcast_ref());
            MIRROR.with_borrow_mut(|m| {
                *m = Mirror {
                    view: Some(v.inner()),
                    ..Mirror::default()
                };
            });
        });
    });
}

fn circle() -> cairo::Region {
    let region = cairo::Region::create();
    let r = REACH as i32;
    for y in -r..r {
        let half = ((r * r - y * y) as f64).sqrt() as i32;
        let row = cairo::RectangleInt::new(CENTER.0 as i32 - half, CENTER.1 as i32 + y, half * 2, 1);
        let _ = region.union_rectangle(&row);
    }
    region
}

fn watch(view: &gtk::Widget) {
    view.add_events(gdk::EventMask::POINTER_MOTION_MASK | gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
    let scale = |v: &gtk::Widget| v.scale_factor() as f64;
    // Cada paso del cursor llega al momento, sin esperar al próximo cuadro.
    let at_once = |v: &gtk::Widget| {
        if let Some(w) = v.window() {
            w.set_event_compression(false);
        }
    };
    view.connect_realize(at_once);
    at_once(view);
    view.connect_motion_notify_event(move |v, e| {
        moved(e.position(), e.root(), scale(v));
        glib::Propagation::Proceed
    });
    view.connect_button_press_event(|_, _| {
        photograph();
        tracked(|t| t.pressed = corner_seen(&t.corners, Instant::now()));
        glib::Propagation::Proceed
    });
    view.connect_button_release_event(move |v, e| {
        moved(e.position(), e.root(), scale(v));
        // Si al soltarla la bolita se va a otro lugar, después llega el aviso de que salió.
        tracked(|t| {
            t.thrown = speed(&t.trail, Instant::now());
            (t.pressed, t.inside) = (None, true);
        });
        glib::Propagation::Proceed
    });
    view.connect_enter_notify_event(move |v, e| {
        moved(e.position(), e.root(), scale(v));
        glib::Propagation::Proceed
    });
    view.connect_leave_notify_event(|_, e| {
        // Al apretar el botón también avisa, sin que el cursor se haya ido.
        // En X11, al soltarlo avisa solo si quedó fuera.
        tracked(|t| {
            if e.mode() == gdk::CrossingMode::Normal || (!t.layered && e.mode() == gdk::CrossingMode::Ungrab) {
                t.inside = false;
            }
        });
        glib::Propagation::Proceed
    });
}

fn moved(inside: Point, root: Point, scale: f64) {
    let now = Instant::now();
    tracked(|t| {
        // GTK no siempre avisa que entró: basta con que se mueva aquí.
        t.inside = true;
        t.cursor = if t.layered {
            let corner = t.pressed.or_else(|| corner_seen(&t.corners, now)).unwrap_or_default();
            (corner.0 + inside.0, corner.1 + inside.1)
        } else {
            (root.0 * scale, root.1 * scale)
        };
        let x = if t.layered { t.cursor.0 } else { root.0 };
        t.trail.push_back((now, x));
        while t.trail.len() > 60 {
            t.trail.pop_front();
        }
    });
}

fn monitor(s: &Screen) -> Option<gdk::Monitor> {
    let display = gdk::Display::default()?;
    (0..display.n_monitors()).filter_map(|i| display.monitor(i)).find(|m| {
        let g = m.geometry();
        (g.x() - s.x as i32).abs() < 2 && (g.y() - s.y as i32).abs() < 2
    })
}

/// Lleva la ventana a `corner`, en la pantalla `screen`. A la bolita agarrada la reemplazan copias:
/// ver [`Mirror`].
pub fn put(app: &AppHandle, label: &'static str, corner: Point, screen: Screen, held: bool) {
    if label == BALL && !held {
        tracked(|t| {
            t.corners.push_back((Instant::now(), corner));
            while t.corners.len() > 40 {
                t.corners.pop_front();
            }
        });
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let (Some(l), Some(window)) = (layers(), handle.get_webview_window(label)) else {
            return;
        };
        let Ok(gtk) = window.gtk_window() else { return };
        if label == BALL {
            mirror(l, corner, (gtk.allocated_width(), gtk.allocated_height()), held);
            if held {
                return;
            }
        }
        let w = gtk.as_ptr().cast();
        let changed = label != BALL || tracked(|t| t.screen.replace(screen) != Some(screen));
        // SAFETY: como en `dress`.
        unsafe {
            if changed && let Some(m) = monitor(&screen) {
                (l.monitor)(w, m.as_ptr().cast());
            }
            (l.margin)(w, LEFT, (corner.0 - screen.x).round() as c_int);
            (l.margin)(w, TOP, (corner.1 - screen.y).round() as c_int);
        }
    });
}

/// Mientras la llevan en la mano, la bolita verdadera se queda quieta e invisible donde la agarraron
/// y lo que se mueve es una copia en cada pantalla que toca, dibujada con fotos de ella.
///
/// Así se la ve pasar de una pantalla a otra, que con una sola ventana no se puede sin soltarla. Y
/// el cursor se mide desde un punto fijo: algunos escritorios lo miden desde donde la agarraron y
/// otros, como COSMIC, desde donde está en cada momento.
#[derive(Default)]
struct Mirror {
    view: Option<WebView>,
    photo: Option<cairo::ImageSurface>,
    asked: bool,
    copies: Vec<(gdk::Monitor, gtk::Window)>,
    /// La verdadera no se dibuja.
    away: bool,
    /// Cuenta las veces que la soltaron, para que un aviso viejo no quite copias nuevas.
    drops: u32,
}

thread_local! {
    static MIRROR: RefCell<Mirror> = RefCell::default();
}

/// Lo que tarda la verdadera en reaparecer: hasta entonces siguen las copias.
const ARRIVES: Duration = Duration::from_millis(200);

fn mirror(l: &Layers, corner: Point, size: (i32, i32), held: bool) {
    let area = gdk::Rectangle::new(corner.0.round() as i32, corner.1.round() as i32, size.0, size.1);
    let missing: Vec<gdk::Monitor> = MIRROR.with_borrow_mut(|m| {
        for (monitor, copy) in &m.copies {
            place_copy(l, copy, &area, monitor);
        }
        let Some(display) = gdk::Display::default().filter(|_| held && m.photo.is_some()) else {
            return vec![];
        };
        // La que ya no toca su pantalla se va; la que falta se crea.
        m.copies.retain(|(monitor, copy)| {
            let stays = monitor.geometry().intersect(&area).is_some();
            if !stays {
                // SAFETY: nadie más la usa.
                unsafe { copy.destroy() };
            }
            stays
        });
        (0..display.n_monitors())
            .filter_map(|i| display.monitor(i))
            .filter(|n| n.geometry().intersect(&area).is_some() && m.copies.iter().all(|c| c.0 != *n))
            .collect()
    });
    for monitor in missing {
        let copy = copy_on(l, &area, &monitor);
        MIRROR.with_borrow_mut(|m| m.copies.push((monitor, copy)));
        photograph();
    }
    if !held && MIRROR.with_borrow(|m| m.away) {
        hide(false);
        let drops = MIRROR.with_borrow_mut(|m| {
            m.drops += 1;
            m.drops
        });
        glib::timeout_add_local_once(ARRIVES, move || {
            // Si la volvieron a agarrar, las copias siguen haciendo falta.
            let old = MIRROR.with_borrow_mut(|m| if m.away || m.drops != drops { vec![] } else { std::mem::take(&mut m.copies) });
            for (_, copy) in old {
                // SAFETY: nadie más la usa.
                unsafe { copy.destroy() };
            }
        });
    }
}

/// Deja de dibujar la verdadera, o vuelve a hacerlo.
fn hide(away: bool) {
    let view = MIRROR.with_borrow_mut(|m| {
        m.away = away;
        m.view.clone()
    });
    if let Some(window) = view.and_then(|v| v.toplevel()) {
        window.queue_draw();
    }
}

fn copy_on(l: &Layers, area: &gdk::Rectangle, monitor: &gdk::Monitor) -> gtk::Window {
    let copy = gtk::Window::new(gtk::WindowType::Toplevel);
    copy.set_app_paintable(true);
    copy.set_visual(gdk::Screen::default().and_then(|s| s.rgba_visual()).as_ref());
    copy.set_size_request(area.width(), area.height());
    let w = copy.as_ptr().cast();
    // SAFETY: como en `dress`.
    unsafe {
        (l.init)(w);
        (l.layer)(w, ABOVE_ALL);
        (l.monitor)(w, monitor.as_ptr().cast());
        (l.zone)(w, -1);
        (l.anchor)(w, LEFT, 1);
        (l.anchor)(w, TOP, 1);
    }
    place_copy(l, &copy, area, monitor);
    copy.input_shape_combine_region(Some(&cairo::Region::create()));
    copy.connect_draw(|_, c| {
        c.set_operator(cairo::Operator::Source);
        let first = MIRROR.with_borrow(|m| {
            match &m.photo {
                Some(photo) => _ = c.set_source_surface(photo, 0.0, 0.0),
                None => c.set_source_rgba(0.0, 0.0, 0.0, 0.0),
            }
            !m.away
        });
        let _ = c.paint();
        // Con la copia a la vista, ya se puede esconder la verdadera.
        if first && tracked(|t| t.pressed.is_some()) {
            glib::idle_add_local_once(|| hide(true));
        }
        glib::Propagation::Stop
    });
    copy.show();
    copy
}

fn place_copy(l: &Layers, copy: &gtk::Window, area: &gdk::Rectangle, monitor: &gdk::Monitor) {
    let (w, at) = (copy.as_ptr().cast(), monitor.geometry());
    // SAFETY: como en `dress`.
    unsafe {
        (l.margin)(w, LEFT, area.x() - at.x());
        (l.margin)(w, TOP, area.y() - at.y());
    }
}

/// Pide una foto de la bolita, y otra al llegar mientras haya copias a la vista.
fn photograph() {
    let view = MIRROR.with_borrow_mut(|m| if std::mem::replace(&mut m.asked, true) { None } else { m.view.clone() });
    let Some(view) = view else { return };
    view.snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::TRANSPARENT_BACKGROUND,
        gtk::gio::Cancellable::NONE,
        |photo| {
            let again = MIRROR.with_borrow_mut(|m| {
                m.asked = false;
                // Viene en píxeles, sin decir cuántos hay por unidad.
                if let (Some(photo), Some(view)) = (photo.ok().and_then(|p| cairo::ImageSurface::try_from(p).ok()), &m.view) {
                    let k = photo.width() as f64 / view.allocated_width().max(1) as f64;
                    photo.set_device_scale(k, k);
                    m.photo = Some(photo);
                }
                for (_, copy) in &m.copies {
                    copy.queue_draw();
                }
                !m.copies.is_empty()
            });
            if again {
                glib::timeout_add_local_once(Duration::from_millis(8), photograph);
            }
        },
    );
}

/// El panel mide lo que su contenido.
pub fn resize(app: &AppHandle, label: &'static str, size: (f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(gtk) = handle.get_webview_window(label).and_then(|w| w.gtk_window().ok()) {
            let (w, h) = (size.0.ceil() as i32, size.1.ceil() as i32);
            gtk.set_size_request(w, h);
            gtk.resize(w, h);
        }
    });
}

thread_local! {
    static CURTAINS: RefCell<Vec<gtk::Window>> = const { RefCell::new(vec![]) };
}

/// Con capas nadie avisa de un clic en otra ventana: mientras el panel está abierto, una cortina
/// invisible detrás de él lo recibe y lo cierra.
pub fn curtain(app: &AppHandle, open: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        CURTAINS.with_borrow_mut(|all| {
            let Some(l) = layers() else { return };
            if !open {
                for w in all.drain(..) {
                    // SAFETY: nadie más la usa.
                    unsafe { w.destroy() };
                }
                return;
            }
            let Some(display) = gdk::Display::default().filter(|_| all.is_empty()) else {
                return;
            };
            for m in (0..display.n_monitors()).filter_map(|i| display.monitor(i)) {
                let window = gtk::Window::new(gtk::WindowType::Toplevel);
                window.set_app_paintable(true);
                window.set_visual(gdk::Screen::default().and_then(|s| s.rgba_visual()).as_ref());
                window.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
                let w = window.as_ptr().cast();
                // SAFETY: como en `dress`.
                unsafe {
                    (l.init)(w);
                    (l.layer)(w, ABOVE_WINDOWS);
                    (l.monitor)(w, m.as_ptr().cast());
                    (l.zone)(w, -1);
                    for edge in EDGES {
                        (l.anchor)(w, edge, 1);
                    }
                }
                let app = handle.clone();
                window.connect_button_press_event(move |_, _| {
                    let app = app.clone();
                    std::thread::spawn(move || crate::ball::close(&app));
                    glib::Propagation::Stop
                });
                window.show();
                all.push(window);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mide_el_cursor_desde_donde_se_ve_la_bolita() {
        let now = Instant::now();
        let at = |ms: u64, x: f64| (now - Duration::from_millis(ms), (x, 0.0));
        let corners = VecDeque::from([at(60, 10.0), at(25, 20.0), at(5, 30.0)]);
        assert_eq!(corner_seen(&corners, now), Some((20.0, 0.0)));
        assert_eq!(corner_seen(&VecDeque::from([at(5, 30.0)]), now), Some((30.0, 0.0)));
        assert_eq!(corner_seen(&VecDeque::new(), now), None);
    }

    #[test]
    fn distingue_lanzarla_de_soltarla() {
        let now = Instant::now();
        let at = |ms: u64, x: f64| (now - Duration::from_millis(ms), x);
        assert!(speed(&VecDeque::from([at(100, 0.0), at(50, 60.0), at(10, 120.0)]), now) > 1000.0);
        assert_eq!(speed(&VecDeque::from([at(400, 0.0), at(350, 120.0)]), now), 0.0, "se detuvo antes de soltarla");
        assert_eq!(speed(&VecDeque::new(), now), 0.0);
    }
}
