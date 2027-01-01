use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("settings format: {0}")]
    Json(#[from] serde_json::Error),
    #[error("file system: {0}")]
    Io(#[from] std::io::Error),
    #[error("database schema {found} is newer than supported {supported}")]
    SchemaTooNew { found: i64, supported: i64 },
    #[error("autostart: {0}")]
    Autostart(String),
    #[error("metrics: {0}")]
    Metrics(&'static str),
    #[error("internal: {0}")]
    Internal(&'static str),
}

impl Error {
    /// Стабільний код для інтерфейсу.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "database",
            Self::Json(_) => "settings_format",
            Self::Io(_) => "io",
            Self::SchemaTooNew { .. } => "schema_too_new",
            Self::Autostart(_) => "autostart",
            Self::Metrics(_) => "metrics",
            Self::Internal(_) => "internal",
        }
    }

    /// Текст для користувача. Технічні подробиці лишаються в журналі.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Database(_) => "Не вдалося звернутися до локальної бази. Перезапустіть програму.",
            Self::Json(_) => "Не вдалося прочитати налаштування.",
            Self::Io(_) => "Немає доступу до папки даних програми.",
            Self::SchemaTooNew { .. } => {
                "Дані створено новішою версією програми. Встановіть останнє оновлення."
            }
            Self::Autostart(_) => "Windows не дозволила змінити автозапуск.",
            Self::Metrics(_) => "Не вдалося виміряти навантаження.",
            Self::Internal(_) => "Внутрішня помилка програми. Подробиці є в журналі.",
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.code())?;
        out.serialize_field("message", self.user_message())?;
        out.end()
    }
}
