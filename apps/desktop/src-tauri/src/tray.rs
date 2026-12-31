use std::sync::atomic::Ordering::SeqCst;

use application::Ball;
use tauri::{
    AppHandle, Manager, Wry,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{show_window, state::AppState};

const READY: Image = tauri::include_image!("icons/bandeja-lista.png");
const LIVE: Image = tauri::include_image!("icons/bandeja-grabando.png");
const SILENT: Image = tauri::include_image!("icons/bandeja-sin-sonido.png");
const PAUSED: Image = tauri::include_image!("icons/bandeja-en-pausa.png");

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<AppState>();
    let active = state.active.lock().unwrap();
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::new(app)?;
    menu.append(&item("open", "Abrir")?)?;
    let off = state.settings().ball == Ball::Off || crate::ball::away(app);
    menu.append(&item("ball", if off { "Mostrar la bolita" } else { "Ocultar la bolita" })?)?;
    if let Some(a) = active.as_ref() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        if a.live {
            menu.append(&item("pause", if a.controls.paused.load(SeqCst) { "Continuar" } else { "Pausar" })?)?;
            if a.mic {
                menu.append(&item(
                    "mute",
                    if a.controls.muted.load(SeqCst) {
                        "Activar mi micrófono"
                    } else {
                        "Silenciar mi micrófono"
                    },
                )?)?;
            }
        }
        menu.append(&item("stop", "Terminar y guardar")?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("quit", "Salir")?)?;
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let tray = TrayIconBuilder::with_id("main")
        .tooltip("Transcriptor local")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .icon(READY);
    tray.on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            show_window(tray.app_handle());
        }
    })
    .on_menu_event(|app, event| {
        match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => quit(app),
            "ball" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let mut settings = app.state::<AppState>().settings();
                    // Si solo estaba oculta por ahora, basta con traerla de vuelta.
                    settings.ball = match settings.ball {
                        Ball::Off => Ball::Always,
                        on if crate::ball::back(&app) => on,
                        _ => Ball::Off,
                    };
                    settings.ball_offered = true;
                    let _ = crate::commands::apply(&app, settings);
                });
            }
            action => {
                let _ = crate::commands::control(app.clone(), app.state(), action.into());
            }
        };
    })
    .build(app)?;
    Ok(())
}

/// Con algo en curso, primero se guarda.
fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if let Some(a) = state.active.lock().unwrap().as_ref() {
            a.controls.stop.store(true, SeqCst);
        }
        // Lo que no alcance a terminar se retoma al volver a abrir.
        for _ in 0..100 {
            if !state.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        app.exit(0);
    });
}

pub fn update(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(tray) = handle.tray_by_id("main") else { return };
        if let Ok(m) = menu(&handle) {
            let _ = tray.set_menu(Some(m));
        }
        let state = handle.state::<AppState>();
        let (text, icon) = match state.active.lock().unwrap().as_ref() {
            None => ("Transcriptor local".to_string(), READY),
            Some(a) if a.controls.paused.load(SeqCst) => ("Transcriptor local: en pausa".into(), PAUSED),
            Some(a) if a.live && a.silent => (format!("No se oye nada en {}", a.source), SILENT),
            Some(a) if a.live && a.mic && !a.controls.muted.load(SeqCst) => (format!("Escuchando {} y tu micrófono", a.source), LIVE),
            Some(a) if a.live => (format!("Escuchando {}", a.source), LIVE),
            Some(a) => (format!("Transcribiendo {}", a.title), READY),
        };
        let _ = tray.set_tooltip(Some(text));
        let _ = tray.set_icon(Some(icon));
    });
}
