use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("speech engine did not start: {0}")]
    Engine(String),
    #[error("synthesis failed: {0}")]
    Synthesis(String),
    #[error("output device is not available")]
    NoDevice,
    #[error("audio output: {0}")]
    Audio(String),
    #[error("nothing to read")]
    Empty,
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Engine(_) => "engine",
            Self::Synthesis(_) => "synthesis",
            Self::NoDevice => "no_device",
            Self::Audio(_) => "audio",
            Self::Empty => "empty",
        }
    }

    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Engine(_) => {
                "Голос не запустився. Встановіть Microsoft Visual C++ Redistributable (x64) або перевстановіть програму."
            }
            Self::Synthesis(_) => "Не вдалося озвучити повідомлення. Подробиці є в журналі.",
            Self::NoDevice => "Пристрій відтворення недоступний. Виберіть інший в Audio Settings.",
            Self::Audio(_) => {
                "Windows не дозволила відтворити звук. Перевірте пристрій в Audio Settings."
            }
            Self::Empty => "У тексті немає слів, які можна прочитати.",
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
