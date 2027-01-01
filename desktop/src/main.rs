#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod logging;
mod state;
mod tray;
mod window;

use sa_core::{settings::Settings, storage::Storage};
use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::state::AppState;

/// Прапорець, з яким програму запускає Windows після входу користувача.
const MINIMIZED_FLAG: &str = "--minimized";

fn main() {
    let app = tauri::Builder::default()
        // Має бути першим: другий запуск лише відкриває вікно вже запущеної програми.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| window::open(app)))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::get_metrics,
        ])
        .setup(|app| {
            let handle = app.handle();
            app.manage(logging::init(&app.path().app_log_dir()?)?);
            tracing::info!(version = %app.package_info().version, "starting");

            let storage = Storage::open(&app.path().app_data_dir()?.join("stream-assistant.db"))?;
            let settings = Settings::load(&storage)?;
            let minimized =
                settings.start_minimized || std::env::args().any(|arg| arg == MINIMIZED_FLAG);
            app.manage(AppState::new(storage, settings)?);

            tray::create(handle)?;
            window::forward_events(handle);
            if !minimized {
                window::open(handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(error) => {
            tracing::error!(%error, "startup failed");
            eprintln!("Stream Assistant: {error}");
            std::process::exit(1);
        }
    };

    app.run(|app, event| {
        // `code: None` означає, що закрито останнє вікно. Явний вихід має код.
        if let RunEvent::ExitRequested { code: None, api, .. } = event
            && app.state::<AppState>().settings().close_to_tray
        {
            api.prevent_exit();
        }
    });
}
