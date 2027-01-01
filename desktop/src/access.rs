//! Вхід за інвайт-кодом.

use sa_access::{Result, Status};
use tauri::{AppHandle, Manager, State};

use crate::{overlay, state::AppState, window};

type App<'a> = State<'a, AppState>;

/// Вмикає платформи, коли доступ є, і вимикає, коли його забрали.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move { handle.state::<AppState>().access.watch().await });

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut status = app.state::<AppState>().access.status();
        loop {
            let current = status.borrow_and_update().clone();
            let state = app.state::<AppState>();
            state.start_twitch();
            state.start_youtube();
            overlay::apply(&app);
            if current != Status::Open {
                state.tts.clear();
            }
            window::emit(&app, window::MAIN, "access-status", current);
            if status.changed().await.is_err() {
                return;
            }
        }
    });
}

#[tauri::command(async)]
pub fn access_view(state: App<'_>) -> Status {
    state.access.status().borrow().clone()
}

#[tauri::command]
pub async fn access_activate(state: App<'_>, code: String) -> Result<()> {
    state.access.activate(&code).await
}

#[tauri::command]
pub async fn access_retry(state: App<'_>) -> Result<()> {
    state.access.check().await;
    Ok(())
}
