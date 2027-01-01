use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

use sa_core::{Result, bus::EventBus, metrics::Meter, settings::Settings, storage::Storage};

pub struct AppState {
    pub bus: EventBus,
    pub started: Instant,
    storage: Storage,
    settings: RwLock<Settings>,
    meter: Mutex<Meter>,
}

impl AppState {
    pub fn new(storage: Storage, settings: Settings) -> Result<Self> {
        Ok(Self {
            bus: EventBus::default(),
            started: Instant::now(),
            storage,
            settings: RwLock::new(settings),
            meter: Mutex::new(Meter::new()?),
        })
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Спершу диск, потім пам'ять: після помилки обидва лишаються старими.
    pub fn save_settings(&self, new: Settings) -> Result<()> {
        let mut current = self.settings.write().unwrap_or_else(PoisonError::into_inner);
        new.save(&self.storage)?;
        *current = new;
        Ok(())
    }

    pub fn meter(&self) -> MutexGuard<'_, Meter> {
        self.meter.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
