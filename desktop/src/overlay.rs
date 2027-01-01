//! Віконце чату поверх інших вікон.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::{state::AppState, window};

pub const LABEL: &str = "overlay";

const SAVE_DELAY: Duration = Duration::from_millis(500);
/// Координати згорнутого вікна у Windows.
const MINIMIZED: i32 = -32_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Bounds {
    /// Верхній край має бути на екрані, інакше віконце не вдасться перетягнути.
    fn is_reachable(&self, screens: &[(PhysicalPosition<i32>, PhysicalSize<u32>)]) -> bool {
        let center = i64::from(self.x) + i64::from(self.width / 2);
        let top = i64::from(self.y);
        screens.iter().any(|(position, size)| {
            let (left, upper) = (i64::from(position.x), i64::from(position.y));
            (left..left + i64::from(size.width)).contains(&center)
                && (upper..upper + i64::from(size.height)).contains(&top)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub open: bool,
    /// Положення й розмір не можна змінити.
    pub locked: bool,
    /// Зафіксоване віконце пропускає кліки до гри або програми під ним.
    pub click_through: bool,
    /// Непрозорість фону, 0–100 %.
    pub opacity: u8,
    /// Розмір тексту в пікселях.
    pub font_size: u8,
    bounds: Option<Bounds>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            open: false,
            locked: false,
            click_through: true,
            opacity: 60,
            font_size: 16,
            bounds: None,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.opacity = self.opacity.min(100);
        self.font_size = self.font_size.clamp(12, 36);
        self
    }
}

/// Приводить віконце до налаштувань. Створювати вікна можна лише поза головним потоком.
pub fn apply(app: &AppHandle) {
    static TURN: Mutex<()> = Mutex::new(());
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = show_or_hide(&app) {
            tracing::error!(%error, "overlay was not updated");
        }
    });
}

fn show_or_hide(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let settings = state.overlay();
    let existing = app.get_webview_window(LABEL);
    if !settings.open || !state.access.is_open() {
        return existing.map_or(Ok(()), |window| window.destroy());
    }
    let overlay = match existing {
        Some(window) => window,
        None => create(app, settings.bounds)?,
    };
    overlay.set_resizable(!settings.locked)?;
    overlay.set_ignore_cursor_events(settings.locked && settings.click_through)?;
    overlay.set_always_on_top(true)
}

fn create(app: &AppHandle, bounds: Option<Bounds>) -> tauri::Result<WebviewWindow> {
    let overlay = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("WHITEHOST TTS: чат")
        .inner_size(380.0, 480.0)
        .min_inner_size(200.0, 120.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()?;
    let screens: Vec<_> =
        overlay.available_monitors()?.iter().map(|m| (*m.position(), *m.size())).collect();
    if let Some(b) = bounds.filter(|b| b.is_reachable(&screens)) {
        overlay.set_position(PhysicalPosition::new(b.x, b.y))?;
        overlay.set_size(PhysicalSize::new(b.width, b.height))?;
    }
    overlay.show()?;

    let handle = app.clone();
    overlay.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_bounds(&handle),
        // Alt+F4. Програмне закриття цієї події не викликає.
        WindowEvent::CloseRequested { .. } => {
            let settings = Settings { open: false, ..handle.state::<AppState>().overlay() };
            update(&handle, settings);
        }
        _ => {}
    });
    Ok(overlay)
}

/// Під час перетягування подій багато, тому пишемо на диск лише останню.
fn remember_bounds(app: &AppHandle) {
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let turn = LATEST.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SAVE_DELAY).await;
        if LATEST.load(Ordering::Relaxed) != turn {
            return;
        }
        let Some(overlay) = app.get_webview_window(LABEL) else { return };
        let (Ok(position), Ok(size)) = (overlay.outer_position(), overlay.inner_size()) else {
            return;
        };
        if position.x <= MINIMIZED || size.width == 0 {
            return;
        }
        let state = app.state::<AppState>();
        let bounds =
            Bounds { x: position.x, y: position.y, width: size.width, height: size.height };
        save(&state, Settings { bounds: Some(bounds), ..state.overlay() });
    });
}

fn save(state: &AppState, settings: Settings) {
    if let Err(error) = state.save_overlay(settings) {
        tracing::error!(%error, "overlay settings were not saved");
    }
}

fn update(app: &AppHandle, settings: Settings) {
    save(&app.state::<AppState>(), settings.clone());
    changed(app, settings);
}

fn changed(app: &AppHandle, settings: Settings) {
    apply(app);
    for label in [window::MAIN, LABEL] {
        window::emit(app, label, "overlay-settings", settings.clone());
    }
}

pub fn toggle_open(app: &AppHandle) {
    let settings = app.state::<AppState>().overlay();
    update(app, Settings { open: !settings.open, ..settings });
}

pub fn toggle_lock(app: &AppHandle) {
    let settings = app.state::<AppState>().overlay();
    update(app, Settings { locked: !settings.locked, ..settings });
}

#[tauri::command(async)]
pub fn overlay_view(state: State<'_, AppState>) -> Settings {
    state.overlay()
}

/// Положення вікна знає лише ядро, тому з інтерфейсу його не беремо.
#[tauri::command(async)]
pub fn overlay_save(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> sa_core::Result<()> {
    let settings = Settings { bounds: state.overlay().bounds, ..settings }.sanitized();
    state.save_overlay(settings.clone())?;
    changed(&app, settings);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_returns_only_to_visible_place() {
        let screens = [
            (PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1080)),
            (PhysicalPosition::new(-1280, 0), PhysicalSize::new(1280, 1024)),
        ];
        let at = |x, y| Bounds { x, y, width: 400, height: 500 }.is_reachable(&screens);
        assert!(at(0, 0) && at(-1000, 200) && at(-100, 1000));
        assert!(!at(1900, 0) && !at(100, -20) && !at(100, 1080) && !at(5000, 10));
    }

    #[test]
    fn saved_settings_are_kept_and_limited() {
        let saved = r#"{"open":true,"opacity":200,"fontSize":4,"bounds":{"x":1,"y":2,"width":3,"height":4}}"#;
        let settings = serde_json::from_str::<Settings>(saved).unwrap_or_default().sanitized();
        assert_eq!((settings.opacity, settings.font_size), (100, 12));
        assert!(settings.open && settings.bounds.is_some() && settings.click_through);
    }
}
