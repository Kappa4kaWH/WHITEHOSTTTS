//! Налаштування програми. Відсутні поля отримують типові значення.

use serde::{Deserialize, Serialize};

use crate::{Result, storage::Storage};

const KEY: &str = "app";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Хрестик ховає програму в трей, а не завершує її.
    pub close_to_tray: bool,
    /// Запускатися без вікна.
    pub start_minimized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { close_to_tray: true, start_minimized: false }
    }
}

impl Settings {
    /// Пошкоджені налаштування не блокують запуск: беремо типові й пишемо в журнал.
    pub fn load(storage: &Storage) -> Result<Self> {
        let Some(raw) = storage.get(KEY)? else {
            return Ok(Self::default());
        };
        Ok(serde_json::from_str(&raw).unwrap_or_else(|error| {
            tracing::error!(%error, "settings are corrupted, using defaults");
            Self::default()
        }))
    }

    pub fn save(&self, storage: &Storage) -> Result<()> {
        storage.set(KEY, &serde_json::to_string(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_uses_defaults() {
        let storage = Storage::in_memory().unwrap();
        assert_eq!(Settings::load(&storage).unwrap(), Settings::default());
    }

    #[test]
    fn saved_settings_are_loaded() {
        let storage = Storage::in_memory().unwrap();
        let settings = Settings { close_to_tray: false, start_minimized: true };
        settings.save(&storage).unwrap();
        assert_eq!(Settings::load(&storage).unwrap(), settings);
    }

    #[test]
    fn old_and_unknown_fields_are_tolerated() {
        let storage = Storage::in_memory().unwrap();
        storage.set(KEY, r#"{"startMinimized":true,"future":1}"#).unwrap();
        let settings = Settings::load(&storage).unwrap();
        assert!(settings.start_minimized && settings.close_to_tray);
    }

    #[test]
    fn corrupted_settings_fall_back() {
        let storage = Storage::in_memory().unwrap();
        storage.set(KEY, "{oops").unwrap();
        assert_eq!(Settings::load(&storage).unwrap(), Settings::default());
    }
}
