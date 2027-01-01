use std::sync::Arc;

use sa_twitch::TokenStore;

/// Вхід зберігає Диспетчер облікових даних Windows, зашифрованим для поточного користувача.
#[cfg(windows)]
pub fn twitch_store() -> Arc<dyn TokenStore> {
    Arc::new(windows::CredentialManager)
}

/// Програма випускається для Windows. На інших системах вхід не переживає перезапуск.
#[cfg(not(windows))]
pub fn twitch_store() -> Arc<dyn TokenStore> {
    Arc::new(sa_twitch::MemoryStore::default())
}

#[cfg(windows)]
mod windows {
    use keyring_core::{CredentialStore, Entry, Error as KeyringError};
    use sa_twitch::{Error, Result, TokenStore, Tokens};
    use std::sync::Arc;

    pub struct CredentialManager;

    fn entry() -> Result<Entry> {
        let store: Arc<CredentialStore> =
            windows_native_keyring_store::Store::new().map_err(storage)?;
        Entry::new_in_store(&store, "WHITEHOST TTS", "twitch").map_err(storage)
    }

    fn storage(error: KeyringError) -> Error {
        Error::Storage(error.to_string())
    }

    impl TokenStore for CredentialManager {
        fn load(&self) -> Result<Option<Tokens>> {
            match entry()?.get_secret() {
                // Пошкоджений запис рівнозначний відсутньому: користувач увійде ще раз.
                Ok(secret) => Ok(serde_json::from_slice(&secret).ok()),
                Err(KeyringError::NoEntry) => Ok(None),
                Err(error) => Err(storage(error)),
            }
        }

        fn save(&self, tokens: &Tokens) -> Result<()> {
            entry()?.set_secret(&serde_json::to_vec(tokens)?).map_err(storage)
        }

        fn clear(&self) -> Result<()> {
            match entry()?.delete_credential() {
                Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
                Err(error) => Err(storage(error)),
            }
        }
    }
}
