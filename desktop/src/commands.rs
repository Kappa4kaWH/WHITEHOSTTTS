//! Команди, доступні вікну. Усі виконуються поза головним потоком.

use sa_core::{Error, Result, metrics::Metrics, settings::Settings};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::{feed::Snapshot, state::AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    uptime_seconds: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    /// Зберігає сама Windows, тому це завжди фактичний стан.
    autostart: bool,
}

#[tauri::command(async)]
pub fn app_info(app: AppHandle, state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        uptime_seconds: state.started.elapsed().as_secs(),
    }
}

#[tauri::command(async)]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> Result<SettingsView> {
    Ok(SettingsView { settings: state.settings(), autostart: autostart_enabled(&app)? })
}

#[tauri::command(async)]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    view: SettingsView,
) -> Result<SettingsView> {
    if view.autostart != autostart_enabled(&app)? {
        let autolaunch = app.autolaunch();
        let result = if view.autostart { autolaunch.enable() } else { autolaunch.disable() };
        result.map_err(|e| logged(Error::Autostart(e.to_string())))?;
    }
    state.save_settings(view.settings).map_err(logged)?;
    get_settings(app, state)
}

#[tauri::command(async)]
pub fn get_metrics(state: State<'_, AppState>) -> Result<Metrics> {
    state.meter().sample().map_err(logged)
}

/// Останні повідомлення й події: вікно могло бути закрите, коли вони надійшли.
#[tauri::command(async)]
pub fn get_feed(state: State<'_, AppState>) -> Snapshot {
    state.feed.snapshot()
}

fn autostart_enabled(app: &AppHandle) -> Result<bool> {
    app.autolaunch().is_enabled().map_err(|e| logged(Error::Autostart(e.to_string())))
}

fn logged(error: Error) -> Error {
    tracing::error!(%error, "command failed");
    error
}
