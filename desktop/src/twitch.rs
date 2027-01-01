//! Команди Twitch для вікна.

use sa_twitch::{ChatMode, ChatSettings, Error, Result, Status, UserInfo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    state::{AppState, BUILT_IN_CLIENT_ID, TwitchConfig},
    window,
};

type App<'a> = State<'a, AppState>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TwitchView {
    status: Status,
    enabled: bool,
    client_id: String,
    /// ID вбудовано у програму, тому друзям не треба його вводити.
    built_in: bool,
}

/// Повідомляє вікно про кожну зміну стану.
pub fn forward_status(app: &AppHandle) {
    let app = app.clone();
    let mut status = app.state::<AppState>().twitch.status();
    tauri::async_runtime::spawn(async move {
        while status.changed().await.is_ok() {
            let current = status.borrow_and_update().clone();
            if app.get_webview_window(window::LABEL).is_some()
                && let Err(error) = app.emit_to(window::LABEL, "twitch-status", current)
            {
                tracing::warn!(%error, "twitch status was not delivered");
            }
        }
    });
}

fn save(state: &AppState, config: TwitchConfig) -> Result<()> {
    state.save_twitch_config(config).map_err(|error| {
        tracing::error!(%error, "twitch settings were not saved");
        Error::Storage(error.to_string())
    })
}

#[tauri::command(async)]
pub fn twitch_view(state: App<'_>) -> TwitchView {
    let config = state.twitch_config();
    TwitchView {
        status: state.twitch.status().borrow().clone(),
        enabled: config.enabled,
        client_id: config.client_id,
        built_in: BUILT_IN_CLIENT_ID.is_some(),
    }
}

#[tauri::command(async)]
pub fn twitch_set_client_id(state: App<'_>, id: String) -> Result<()> {
    let id = id.trim().to_owned();
    if BUILT_IN_CLIENT_ID.is_some()
        || id.len() < 20
        || !id.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err(Error::BadClientId);
    }
    state.twitch.set_client_id(id.clone())?;
    save(&state, TwitchConfig { client_id: id, ..state.twitch_config() })
}

#[tauri::command(async)]
pub fn twitch_set_enabled(state: App<'_>, enabled: bool) -> Result<()> {
    save(&state, TwitchConfig { enabled, ..state.twitch_config() })?;
    state.start_twitch();
    Ok(())
}

#[tauri::command(async)]
pub fn twitch_sign_in(state: App<'_>) -> Result<()> {
    save(&state, TwitchConfig { enabled: true, ..state.twitch_config() })?;
    state.twitch.sign_in();
    Ok(())
}

#[tauri::command(async)]
pub fn twitch_cancel_sign_in(state: App<'_>) {
    state.twitch.disconnect();
}

/// Адресу беремо зі стану, а не з вікна, і відкриваємо лише сайт Twitch.
#[tauri::command(async)]
pub fn twitch_open_activation(app: AppHandle, state: App<'_>) -> Result<()> {
    let status = state.twitch.status().borrow().clone();
    let Status::AwaitingUser { url, .. } = status else {
        return Err(Error::CodeExpired);
    };
    if !url.starts_with("https://www.twitch.tv/") {
        return Err(Error::Protocol("unexpected activation address".into()));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::Protocol(e.to_string()))
}

#[tauri::command]
pub async fn twitch_sign_out(state: App<'_>) -> Result<()> {
    state.twitch.sign_out().await
}

#[tauri::command]
pub async fn twitch_send(state: App<'_>, text: String, reply_to: Option<String>) -> Result<()> {
    state.twitch.session()?.send_message(&text, reply_to.as_deref()).await
}

#[tauri::command]
pub async fn twitch_delete_message(state: App<'_>, id: String) -> Result<()> {
    state.twitch.session()?.delete_message(&id).await
}

#[tauri::command]
pub async fn twitch_ban(state: App<'_>, user_id: String, seconds: Option<u32>) -> Result<()> {
    state.twitch.session()?.ban(&user_id, seconds).await
}

#[tauri::command]
pub async fn twitch_unban(state: App<'_>, user_id: String) -> Result<()> {
    state.twitch.session()?.unban(&user_id).await
}

#[tauri::command]
pub async fn twitch_set_moderator(state: App<'_>, user_id: String, moderator: bool) -> Result<()> {
    state.twitch.session()?.set_moderator(&user_id, moderator).await
}

#[tauri::command]
pub async fn twitch_user_info(state: App<'_>, login: String) -> Result<UserInfo> {
    state.twitch.session()?.user_info(&login).await
}

#[tauri::command]
pub async fn twitch_chat_settings(state: App<'_>) -> Result<ChatSettings> {
    state.twitch.session()?.chat_settings().await
}

#[tauri::command]
pub async fn twitch_set_chat_mode(
    state: App<'_>,
    mode: ChatMode,
    enabled: bool,
    value: Option<u32>,
) -> Result<ChatSettings> {
    state.twitch.session()?.set_chat_mode(mode, enabled, value).await
}
