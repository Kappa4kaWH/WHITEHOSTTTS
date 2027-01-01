//! Вхід у Twitch і YouTube та доступ за кодом зберігає Диспетчер облікових даних Windows,
//! зашифрованими для поточного користувача.

use std::sync::Arc;

use sa_access::GrantStore;
use sa_twitch::TokenStore;
use sa_youtube::LoginStore;

#[cfg(windows)]
pub fn twitch_store() -> Arc<dyn TokenStore> {
    Arc::new(windows::Twitch)
}

#[cfg(windows)]
pub fn youtube_store() -> Arc<dyn LoginStore> {
    Arc::new(windows::Youtube)
}

#[cfg(windows)]
pub fn access_store() -> Arc<dyn GrantStore> {
    Arc::new(windows::Access)
}

/// Програма випускається для Windows. На інших системах вхід не переживає перезапуск.
#[cfg(not(windows))]
pub fn twitch_store() -> Arc<dyn TokenStore> {
    Arc::new(sa_twitch::MemoryStore::default())
}

#[cfg(not(windows))]
pub fn youtube_store() -> Arc<dyn LoginStore> {
    Arc::new(sa_youtube::MemoryStore::default())
}

#[cfg(not(windows))]
pub fn access_store() -> Arc<dyn GrantStore> {
    Arc::new(sa_access::MemoryStore::default())
}

#[cfg(windows)]
mod windows {
    use std::sync::Arc;

    use keyring_core::{CredentialStore, Entry, Error, Result};
    use sa_access::{Grant, GrantStore};
    use sa_twitch::{TokenStore, Tokens};
    use sa_youtube::{Login, LoginStore};
    use serde::{Serialize, de::DeserializeOwned};

    pub struct Twitch;
    pub struct Youtube;
    pub struct Access;

    fn entry(name: &str) -> Result<Entry> {
        let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new()?;
        Entry::new_in_store(&store, "WHITEHOST TTS", name)
    }

    fn load<T: DeserializeOwned>(name: &str) -> Result<Option<T>> {
        match entry(name)?.get_secret() {
            // Пошкоджений запис рівнозначний відсутньому: користувач увійде ще раз.
            Ok(secret) => Ok(serde_json::from_slice(&secret).ok()),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn save<T: Serialize>(name: &str, value: &T) -> Result<()> {
        let secret = serde_json::to_vec(value)
            .map_err(|e| Error::Invalid(name.to_owned(), e.to_string()))?;
        entry(name)?.set_secret(&secret)
    }

    fn clear(name: &str) -> Result<()> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn twitch_error(error: Error) -> sa_twitch::Error {
        sa_twitch::Error::Storage(error.to_string())
    }

    fn youtube_error(error: Error) -> sa_youtube::Error {
        sa_youtube::Error::Storage(error.to_string())
    }

    fn access_error(error: Error) -> sa_access::Error {
        sa_access::Error::Storage(error.to_string())
    }

    impl TokenStore for Twitch {
        fn load(&self) -> sa_twitch::Result<Option<Tokens>> {
            load("twitch").map_err(twitch_error)
        }
        fn save(&self, tokens: &Tokens) -> sa_twitch::Result<()> {
            save("twitch", tokens).map_err(twitch_error)
        }
        fn clear(&self) -> sa_twitch::Result<()> {
            clear("twitch").map_err(twitch_error)
        }
    }

    impl LoginStore for Youtube {
        fn load(&self) -> sa_youtube::Result<Option<Login>> {
            load("youtube").map_err(youtube_error)
        }
        fn save(&self, login: &Login) -> sa_youtube::Result<()> {
            save("youtube", login).map_err(youtube_error)
        }
        fn clear(&self) -> sa_youtube::Result<()> {
            clear("youtube").map_err(youtube_error)
        }
    }

    impl GrantStore for Access {
        fn load(&self) -> sa_access::Result<Option<Grant>> {
            load("access").map_err(access_error)
        }
        fn save(&self, grant: &Grant) -> sa_access::Result<()> {
            save("access", grant).map_err(access_error)
        }
        fn clear(&self) -> sa_access::Result<()> {
            clear("access").map_err(access_error)
        }
    }
}
