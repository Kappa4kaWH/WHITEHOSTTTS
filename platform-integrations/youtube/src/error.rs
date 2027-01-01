use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("google client was rejected")]
    BadClient,
    #[error("youtube api is not enabled in the project")]
    ApiDisabled,
    #[error("not signed in")]
    SignedOut,
    #[error("authorization expired or revoked")]
    AuthExpired,
    #[error("sign-in was declined")]
    Declined,
    #[error("sign-in took too long")]
    TimedOut,
    #[error("no active broadcast")]
    NotLive,
    #[error("live streaming is not enabled on the channel")]
    LiveNotEnabled,
    #[error("chat is disabled")]
    ChatDisabled,
    #[error("chat ended")]
    ChatEnded,
    #[error("daily quota exceeded")]
    Quota,
    #[error("rate limited")]
    RateLimited,
    #[error("ban is not known")]
    UnknownBan,
    #[error("rejected: {0}")]
    Rejected(String),
    #[error("youtube unavailable: {0}")]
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
            Self::BadClient => "bad_client",
            Self::ApiDisabled => "api_disabled",
            Self::SignedOut => "signed_out",
            Self::AuthExpired => "auth_expired",
            Self::Declined => "declined",
            Self::TimedOut => "timed_out",
            Self::NotLive => "not_live",
            Self::LiveNotEnabled => "live_not_enabled",
            Self::ChatDisabled => "chat_disabled",
            Self::ChatEnded => "chat_ended",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::UnknownBan => "unknown_ban",
            Self::Rejected(_) => "rejected",
            Self::Unavailable(_) => "unavailable",
            Self::Network(_) => "network",
            Self::Protocol(_) => "protocol",
            Self::Storage(_) => "storage",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::BadClient => {
                "Google не прийняв ключі програми. Власнику треба перевірити їх на сервері.".into()
            }
            Self::ApiDisabled => {
                "У проєкті Google не увімкнено YouTube Data API v3. Це робить власник програми."
                    .into()
            }
            Self::SignedOut => "Спочатку увійдіть у YouTube.".into(),
            Self::AuthExpired => "Вхід у YouTube більше не діє. Увійдіть ще раз.".into(),
            Self::Declined => "Доступ до YouTube не надано. Спробуйте ще раз.".into(),
            Self::TimedOut => "Час на вхід минув. Спробуйте ще раз.".into(),
            Self::NotLive => "Зараз немає активної трансляції на YouTube.".into(),
            Self::LiveNotEnabled => "На цьому каналі YouTube не увімкнено трансляції.".into(),
            Self::ChatDisabled => "Для цієї трансляції YouTube чат вимкнено.".into(),
            Self::ChatEnded => "Чат трансляції YouTube завершено.".into(),
            Self::Quota => {
                "Денний ліміт запитів до YouTube вичерпано. Він оновиться о 10:00 за Києвом.".into()
            }
            Self::RateLimited => "Забагато запитів до YouTube. Зачекайте хвилину.".into(),
            Self::UnknownBan => {
                "Це блокування зроблено не тут або до перезапуску програми. Зніміть його у YouTube Studio."
                    .into()
            }
            Self::Rejected(reason) => format!("YouTube відхилив дію: {reason}"),
            Self::Unavailable(_) => "YouTube тимчасово не відповідає.".into(),
            Self::Network(_) => "Немає з'єднання з YouTube. Перевірте інтернет.".into(),
            Self::Protocol(_) => "YouTube надіслав неочікувану відповідь.".into(),
            Self::Storage(_) => "Windows не дозволила зберегти вхід у YouTube.".into(),
        }
    }

    /// Повторювати немає сенсу: потрібен новий вхід.
    pub(crate) fn needs_user(&self) -> bool {
        matches!(self, Self::BadClient | Self::AuthExpired | Self::SignedOut)
    }

    /// Часті повтори лише витрачатимуть ліміт.
    pub(crate) fn is_slow(&self) -> bool {
        matches!(self, Self::Quota | Self::ApiDisabled | Self::LiveNotEnabled | Self::ChatDisabled)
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
