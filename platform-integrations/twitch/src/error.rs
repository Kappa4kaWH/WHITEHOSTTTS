use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("client id is not configured")]
    NoClientId,
    #[error("client id was rejected")]
    BadClientId,
    #[error("not signed in")]
    SignedOut,
    #[error("authorization expired or revoked")]
    AuthExpired,
    #[error("activation code expired")]
    CodeExpired,
    #[error("missing permission: {0}")]
    MissingScope(String),
    #[error("user not found")]
    UserNotFound,
    #[error("rejected: {0}")]
    Rejected(String),
    #[error("rate limited")]
    RateLimited,
    #[error("twitch unavailable: {0}")]
    Unavailable(String),
    #[error("network: {0}")]
    Network(String),
    #[error("unexpected response: {0}")]
    Protocol(String),
    #[error("secret storage: {0}")]
    Storage(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoClientId => "no_client_id",
            Self::BadClientId => "bad_client_id",
            Self::SignedOut => "signed_out",
            Self::AuthExpired => "auth_expired",
            Self::CodeExpired => "code_expired",
            Self::MissingScope(_) => "missing_scope",
            Self::UserNotFound => "user_not_found",
            Self::Rejected(_) => "rejected",
            Self::RateLimited => "rate_limited",
            Self::Unavailable(_) => "unavailable",
            Self::Network(_) => "network",
            Self::Protocol(_) => "protocol",
            Self::Storage(_) => "storage",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::NoClientId => "Спочатку вкажіть Client ID застосунку Twitch.".into(),
            Self::BadClientId => {
                "Twitch не прийняв Client ID. Перевірте його та тип застосунку: має бути Public."
                    .into()
            }
            Self::SignedOut => "Спочатку увійдіть у Twitch.".into(),
            Self::AuthExpired => "Вхід у Twitch більше не діє. Увійдіть ще раз.".into(),
            Self::CodeExpired => "Час на підтвердження входу минув. Спробуйте ще раз.".into(),
            Self::MissingScope(_) => {
                "Програма отримала нові можливості, і Twitch має дозволити їх. Увійдіть ще раз."
                    .into()
            }
            Self::UserNotFound => "Такого користувача Twitch не знайдено.".into(),
            Self::Rejected(reason) => format!("Twitch відхилив дію: {reason}"),
            Self::RateLimited => "Забагато запитів до Twitch. Зачекайте хвилину.".into(),
            Self::Unavailable(_) => "Twitch тимчасово не відповідає.".into(),
            Self::Network(_) => "Немає з'єднання з Twitch. Перевірте інтернет.".into(),
            Self::Protocol(_) => "Twitch надіслав неочікувану відповідь.".into(),
            Self::Storage(_) => "Windows не дозволила зберегти вхід у Twitch.".into(),
        }
    }

    /// Повторювати немає сенсу: потрібна дія користувача.
    pub(crate) fn needs_user(&self) -> bool {
        matches!(
            self,
            Self::NoClientId
                | Self::BadClientId
                | Self::SignedOut
                | Self::AuthExpired
                | Self::CodeExpired
                | Self::MissingScope(_)
        )
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        // Без адреси: у ній можуть бути ідентифікатори.
        let error = error.without_url();
        if error.is_decode() {
            Self::Protocol(error.to_string())
        } else {
            Self::Network(error.to_string())
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.code())?;
        out.serialize_field("message", &self.user_message())?;
        out.end()
    }
}
