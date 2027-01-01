use tauri::{
    AppHandle,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{overlay, window};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "Відкрити").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Вийти").build(app)?;
    let chat =
        MenuItemBuilder::with_id("overlay", "Чат поверх вікон: показати або сховати").build(app)?;
    let lock = MenuItemBuilder::with_id("lock", "Чат поверх вікон: зафіксувати або звільнити")
        .build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&open)
        .separator()
        .items(&[&chat, &lock])
        .separator()
        .item(&quit)
        .build()?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("WHITEHOST TTS")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::open(app),
            "overlay" => overlay::toggle_open(app),
            "lock" => overlay::toggle_lock(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::open(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
