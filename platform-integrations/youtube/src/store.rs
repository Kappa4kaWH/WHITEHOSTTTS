use std::sync::{Mutex, PoisonError};

use crate::{Result, auth::Login};

/// Захищене сховище входу. На Windows це Диспетчер облікових даних.
pub trait LoginStore: Send + Sync {
    fn load(&self) -> Result<Option<Login>>;
    fn save(&self, login: &Login) -> Result<()>;
    fn clear(&self) -> Result<()>;
}

/// Лише в пам'яті: для тестів і систем без захищеного сховища.
#[derive(Default)]
pub struct MemoryStore(pub Mutex<Option<Login>>);

impl LoginStore for MemoryStore {
    fn load(&self) -> Result<Option<Login>> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
    fn save(&self, login: &Login) -> Result<()> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(login.clone());
        Ok(())
    }
    fn clear(&self) -> Result<()> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}
