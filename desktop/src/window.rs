use sa_core::bus::AppEvent;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::{overlay, state::AppState};

pub const MAIN: &str = "main";

/// Надсилає подію вікну, якщо воно відкрите.
pub fn emit<T: Serialize + Clone>(app: &AppHandle, label: &str, event: &str, payload: T) {
    if app.get_webview_window(label).is_some()
        && let Err(error) = app.emit_to(label, event, payload)
    {
        tracing::warn!(%error, event, "event was not delivered");
    }
}

/// Показує вікно або створює його заново.
///
/// Закрите вікно знищується разом із WebView2, щоб у треї не займати пам'ять.
/// Створювати вікно з обробника подій на Windows не можна (взаємне блокування), тому окрема задача.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = show_or_create(&app) {
            tracing::error!(%error, "cannot open window");
        }
    });
}

fn show_or_create(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title("WHITEHOST TTS")
        .inner_size(1180.0, 760.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .background_color(tauri::window::Color(14, 17, 22, 255))
        .build()?;
    let app = app.clone();
    window.on_window_event(move |event| {
        // Чат поверх вікон не повинен тримати програму, якщо хрестик має її завершувати.
        if matches!(event, WindowEvent::Destroyed)
            && !app.state::<AppState>().settings().close_to_tray
        {
            app.exit(0);
        }
    });
    Ok(())
}

/// Записує події в історію та передає у вікно, коли воно відкрите.
pub fn forward_events(app: &AppHandle) {
    let app = app.clone();
    let mut events = app.state::<AppState>().bus.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.next().await {
            let state = app.state::<AppState>();
            state.feed.record(&event);
            if let AppEvent::Chat(message) = &event {
                state.viewers.record(message);
            }
            for label in [MAIN, overlay::LABEL] {
                emit(&app, label, "app-event", event.clone());
            }
        }
    });
}
