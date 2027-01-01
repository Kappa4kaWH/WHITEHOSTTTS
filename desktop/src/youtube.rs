//! Команди YouTube для вікна.

use sa_youtube::{Client, Error, Result, Status};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    state::{AppState, YoutubeConfig},
    window,
};

type App<'a> = State<'a, AppState>;

#[derive(Serialize)]
pub struct YoutubeView {
    status: Status,
    enabled: bool,
}

/// Вхід залежить і від сервера власника, і від Google.
#[derive(Serialize)]
#[serde(untagged)]
pub enum SignInError {
    Access(sa_access::Error),
    Youtube(Error),
}

/// Повідомляє вікно про зміни стану та відкриває сторінку входу Google.
pub fn forward_status(app: &AppHandle) {
    let app = app.clone();
    let mut status = app.state::<AppState>().youtube.status();
    tauri::async_runtime::spawn(async move {
        while status.changed().await.is_ok() {
            let current = status.borrow_and_update().clone();
            if let Status::AwaitingUser { url } = &current
                && let Err(error) = open_page(&app, url)
            {
                tracing::error!(%error, "google page was not opened");
            }
            window::emit(&app, window::MAIN, "youtube-status", current);
        }
    });
}

fn open_page(app: &AppHandle, url: &str) -> Result<()> {
    if !url.starts_with("https://accounts.google.com/") {
        return Err(Error::Protocol("unexpected sign-in address".into()));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::Protocol(e.to_string()))
}

fn save(state: &AppState, enabled: bool) -> Result<()> {
    state.save_youtube_config(YoutubeConfig { enabled }).map_err(|error| {
        tracing::error!(%error, "youtube settings were not saved");
        Error::Storage(error.to_string())
    })
}

#[tauri::command(async)]
pub fn youtube_view(state: App<'_>) -> YoutubeView {
    YoutubeView {
        status: state.youtube.status().borrow().clone(),
        enabled: state.youtube_config().enabled,
    }
}

#[tauri::command(async)]
pub fn youtube_set_enabled(state: App<'_>, enabled: bool) -> Result<()> {
    save(&state, enabled)?;
    state.start_youtube();
    Ok(())
}

#[tauri::command]
pub async fn youtube_sign_in(state: App<'_>) -> std::result::Result<(), SignInError> {
    let keys = state.access.google_client().await.map_err(SignInError::Access)?;
    save(&state, true).map_err(SignInError::Youtube)?;
    state.youtube.sign_in(Client { id: keys.id, secret: keys.secret });
    Ok(())
}

#[tauri::command(async)]
pub fn youtube_open_sign_in(app: AppHandle, state: App<'_>) -> Result<()> {
    let status = state.youtube.status().borrow().clone();
    match status {
        Status::AwaitingUser { url } => open_page(&app, &url),
        _ => Err(Error::TimedOut),
    }
}

#[tauri::command(async)]
pub fn youtube_cancel_sign_in(state: App<'_>) {
    state.youtube.disconnect();
}

#[tauri::command]
pub async fn youtube_sign_out(state: App<'_>) -> Result<()> {
    state.youtube.sign_out().await
}

/// Шукає трансляцію одразу, не чекаючи наступної перевірки.
#[tauri::command(async)]
pub fn youtube_find_stream(state: App<'_>) {
    state.start_youtube();
}

#[tauri::command]
pub async fn youtube_send(state: App<'_>, text: String) -> Result<()> {
    state.youtube.session()?.send_message(&text).await
}

#[tauri::command]
pub async fn youtube_delete_message(state: App<'_>, id: String) -> Result<()> {
    state.youtube.session()?.delete_message(&id).await
}

#[tauri::command]
pub async fn youtube_ban(state: App<'_>, user_id: String, seconds: Option<u32>) -> Result<()> {
    state.youtube.session()?.ban(&user_id, seconds).await
}

#[tauri::command]
pub async fn youtube_unban(state: App<'_>, user_id: String) -> Result<()> {
    state.youtube.session()?.unban(&user_id).await
}

#[tauri::command]
pub async fn youtube_set_moderator(state: App<'_>, user_id: String, moderator: bool) -> Result<()> {
    state.youtube.session()?.set_moderator(&user_id, moderator).await
}
