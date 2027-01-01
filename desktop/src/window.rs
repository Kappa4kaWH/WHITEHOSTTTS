use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::state::AppState;

pub const LABEL: &str = "main";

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
    if let Some(window) = app.get_webview_window(LABEL) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("WHITEHOST TTS")
        .inner_size(1180.0, 760.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .background_color(tauri::window::Color(14, 17, 22, 255))
        .build()?;
    Ok(())
}

/// Записує події в історію та передає у вікно, коли воно відкрите.
pub fn forward_events(app: &AppHandle) {
    let app = app.clone();
    let mut events = app.state::<AppState>().bus.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.next().await {
            app.state::<AppState>().feed.record(&event);
            if app.get_webview_window(LABEL).is_none() {
                continue;
            }
            if let Err(error) = app.emit_to(LABEL, "app-event", event) {
                tracing::warn!(%error, "event was not delivered");
            }
        }
    });
}
