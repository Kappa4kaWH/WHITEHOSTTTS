use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("unknown code")]
    Unknown,
    #[error("code already used")]
    Used,
    #[error("code expired")]
    Expired,
    #[error("access revoked")]
    Revoked,
    #[error("google keys are not configured")]
    NoGoogle,
    #[error("server unavailable: {0}")]
    Unavailable(String),
    #[error("secret storage: {0}")]
    Storage(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Used => "used",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
            Self::NoGoogle => "no_google",
            Self::Unavailable(_) => "unavailable",
            Self::Storage(_) => "storage",
        }
    }

    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Unknown => "Такого коду немає. Перевірте, чи правильно його введено.",
            Self::Used => "Цей код уже використано. Попросіть новий.",
            Self::Expired => "Строк дії коду минув. Попросіть новий.",
            Self::Revoked => "Доступ скасовано. Щоб користуватися програмою, попросіть новий код.",
            Self::NoGoogle => {
                "Вхід у YouTube ще не налаштовано: власник має додати ключі Google на сервері."
            }
            Self::Unavailable(_) => {
                "Сервер кодів не відповідає. Перевірте інтернет і спробуйте ще раз."
            }
            Self::Storage(_) => "Windows не дозволила прочитати або зберегти доступ.",
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Unavailable(error.without_url().to_string())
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
