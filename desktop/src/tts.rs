//! Команди озвучування для вікна.

use std::path::PathBuf;

use sa_tts::{Device, Result, Settings, Status, devices};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{state::AppState, window};

type App<'a> = State<'a, AppState>;

#[derive(Serialize)]
pub struct TtsView {
    settings: Settings,
    status: Status,
}

/// Модель і ONNX Runtime лежать поруч із програмою, а під час розробки у сховищі коду.
pub fn assets(app: &AppHandle) -> tauri::Result<PathBuf> {
    if cfg!(debug_assertions) {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tts/assets"));
    }
    Ok(app.path().resource_dir()?.join("tts"))
}

/// Озвучування працює і тоді, коли вікно закрите.
pub fn forward(app: &AppHandle) {
    let handle = app.clone();
    let mut events = app.state::<AppState>().bus.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.next().await {
            handle.state::<AppState>().tts.handle(&event);
        }
    });

    let app = app.clone();
    let mut status = app.state::<AppState>().tts.status();
    tauri::async_runtime::spawn(async move {
        while status.changed().await.is_ok() {
            let current = status.borrow_and_update().clone();
            if app.get_webview_window(window::LABEL).is_some()
                && let Err(error) = app.emit_to(window::LABEL, "tts-status", current)
            {
                tracing::warn!(%error, "tts status was not delivered");
            }
        }
    });
}

#[tauri::command(async)]
pub fn tts_view(state: App<'_>) -> TtsView {
    TtsView { settings: state.tts.settings(), status: state.tts.status().borrow().clone() }
}

#[tauri::command(async)]
pub fn tts_save(state: App<'_>, settings: Settings) -> sa_core::Result<()> {
    state.save_tts(settings).inspect_err(|error| {
        tracing::error!(%error, "tts settings were not saved");
    })
}

#[tauri::command(async)]
pub fn tts_devices() -> Result<Vec<Device>> {
    devices()
}

#[tauri::command(async)]
pub fn tts_test(state: App<'_>, text: String) -> Result<()> {
    state.tts.test(&text)
}

#[tauri::command(async)]
pub fn tts_skip(state: App<'_>) {
    state.tts.skip();
}

#[tauri::command(async)]
pub fn tts_clear(state: App<'_>) {
    state.tts.clear();
}

#[tauri::command(async)]
pub fn tts_set_paused(state: App<'_>, paused: bool) {
    state.tts.set_paused(paused);
}
