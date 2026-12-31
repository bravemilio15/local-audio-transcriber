#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! La ventana, la bandeja y la unión de todas las piezas.

mod ball;
mod bridge;
mod commands;
mod engine;
mod listen;
#[cfg(target_os = "linux")]
mod place;
mod queue;
mod sessions;
mod state;
mod tray;

use std::path::Path;

use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::state::AppState;

/// Argumento con el que arranca junto a Windows o desde el navegador.
pub const BACKGROUND: &str = "--segundo-plano";

pub fn show_window(app: &tauri::AppHandle) {
    if ball::back(app) {
        tray::update(app);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // En Windows, crearla desde un evento de la bandeja o de otra instancia la deja trabada:
    // hace falta que el hilo principal siga libre.
    let app = app.clone();
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
            .title("Transcriptor local")
            .inner_size(1120.0, 780.0)
            .min_inner_size(400.0, 560.0)
            .build();
        if let Err(e) = built {
            eprintln!("no se pudo abrir la ventana: {e}");
        }
    });
}

fn main() {
    #[cfg(target_os = "linux")]
    place::choose_display();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, folder| {
            if !args.iter().any(|a| a == BACKGROUND) {
                show_window(app);
            }
            let files = queue::files(args.into_iter().map(Into::into), Path::new(&folder));
            if !files.is_empty() {
                // Este aviso llega en el hilo de la ventana: no se puede hacer esperar.
                let app = app.clone();
                std::thread::spawn(move || queue::add_files(&app, files));
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().args([BACKGROUND]).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            app.manage(AppState::new(&handle)?);
            tray::create(&handle)?;
            bridge::listen(handle.clone());
            engine::release_when_idle(handle.clone());
            #[cfg(target_os = "linux")]
            place::detect();
            ball::run(handle.clone());
            if !std::env::args().any(|a| a == BACKGROUND) {
                show_window(&handle);
            }
            let files = queue::files(std::env::args_os(), &std::env::current_dir().unwrap_or_default());
            if !files.is_empty() {
                std::thread::spawn(move || queue::add_files(&handle, files));
            }
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(listen::SCHEME, listen::answer)
        .invoke_handler(commands::all())
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar la app");

    app.run(|app, event| match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Focused(false),
            ..
        } if label == ball::PANEL => {
            // Un clic en cualquier otro lugar cierra el panel.
            let app = app.clone();
            std::thread::spawn(move || ball::close(&app));
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if label != "main" => api.prevent_close(),
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            let state = app.state::<AppState>();
            // La interfaz se destruye para liberar memoria; el resto sigue trabajando.
            if !state.busy() && !state.settings().background {
                app.exit(0);
            } else {
                api.prevent_close();
                if !state.busy() {
                    state.engine.release();
                }
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.destroy();
                }
            }
        }
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => app.state::<AppState>().engine.release(),
        _ => {}
    });
}
