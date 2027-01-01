#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod access;
mod commands;
mod credentials;
mod feed;
mod logging;
mod overlay;
mod state;
mod tray;
mod tts;
mod twitch;
mod viewers;
mod window;
mod youtube;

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
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            access::access_view,
            access::access_activate,
            access::access_retry,
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::get_metrics,
            commands::get_feed,
            overlay::overlay_view,
            overlay::overlay_save,
            tts::tts_view,
            tts::tts_save,
            tts::tts_devices,
            tts::tts_test,
            tts::tts_skip,
            tts::tts_clear,
            tts::tts_set_paused,
            viewers::viewers_list,
            viewers::viewers_set_name,
            twitch::twitch_view,
            twitch::twitch_set_client_id,
            twitch::twitch_set_enabled,
            twitch::twitch_sign_in,
            twitch::twitch_open_activation,
            twitch::twitch_cancel_sign_in,
            twitch::twitch_sign_out,
            twitch::twitch_send,
            twitch::twitch_delete_message,
            twitch::twitch_ban,
            twitch::twitch_unban,
            twitch::twitch_set_moderator,
            twitch::twitch_user_info,
            twitch::twitch_chat_settings,
            twitch::twitch_set_chat_mode,
            twitch::twitch_clear_chat,
            twitch::twitch_warn,
            twitch::twitch_set_suspicion,
            twitch::twitch_set_vip,
            twitch::twitch_pinned,
            twitch::twitch_pin,
            twitch::twitch_unpin,
            twitch::twitch_announce,
            twitch::twitch_shoutout,
            twitch::twitch_resolve_held,
            twitch::twitch_shield_mode,
            twitch::twitch_set_shield_mode,
            twitch::twitch_blocked_terms,
            twitch::twitch_add_blocked_term,
            twitch::twitch_remove_blocked_term,
            youtube::youtube_view,
            youtube::youtube_set_enabled,
            youtube::youtube_sign_in,
            youtube::youtube_open_sign_in,
            youtube::youtube_cancel_sign_in,
            youtube::youtube_sign_out,
            youtube::youtube_find_stream,
            youtube::youtube_send,
            youtube::youtube_delete_message,
            youtube::youtube_ban,
            youtube::youtube_unban,
            youtube::youtube_set_moderator,
        ])
        .setup(|app| {
            let handle = app.handle();
            app.manage(logging::init(&app.path().app_log_dir()?)?);
            tracing::info!(version = %app.package_info().version, "starting");

            let storage = Storage::open(&app.path().app_data_dir()?.join("whitehost-tts.db"))?;
            let settings = Settings::load(&storage)?;
            let minimized =
                settings.start_minimized || std::env::args().any(|arg| arg == MINIMIZED_FLAG);
            app.manage(AppState::new(storage, settings, tts::assets(handle)?)?);

            tray::create(handle)?;
            window::forward_events(handle);
            twitch::forward_status(handle);
            youtube::forward_status(handle);
            tts::forward(handle);
            access::start(handle);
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
            eprintln!("WHITEHOST TTS: {error}");
            std::process::exit(1);
        }
    };

    app.run(|_, event| {
        // `code: None` означає, що закрито останнє вікно. Явний вихід має код.
        // Коли хрестик має завершувати програму, це робить саме головне вікно.
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            api.prevent_exit();
        }
    });
}
