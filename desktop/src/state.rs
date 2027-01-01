use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

use sa_core::{Result, bus::EventBus, metrics::Meter, settings::Settings, storage::Storage};
use sa_twitch::{Endpoints, Twitch};
use serde::{Deserialize, Serialize};

use crate::{credentials, feed::Feed};

const TWITCH_KEY: &str = "twitch";

/// Client ID застосунку Twitch. Це відкритий ідентифікатор, не секрет.
pub const BUILT_IN_CLIENT_ID: Option<&str> = Some("hrbfap1tqa7zm92t2e513jk8zkmphn");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TwitchConfig {
    pub client_id: String,
    pub enabled: bool,
}

impl Default for TwitchConfig {
    fn default() -> Self {
        Self { client_id: String::new(), enabled: true }
    }
}

pub struct AppState {
    pub bus: EventBus,
    pub feed: Feed,
    pub started: Instant,
    pub twitch: Twitch,
    storage: Storage,
    settings: RwLock<Settings>,
    twitch_config: RwLock<TwitchConfig>,
    meter: Mutex<Meter>,
}

impl AppState {
    pub fn new(
        storage: Storage,
        settings: Settings,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let bus = EventBus::default();
        let config: TwitchConfig = storage
            .get(TWITCH_KEY)?
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let client_id = BUILT_IN_CLIENT_ID.map_or(config.client_id.clone(), str::to_owned);
        let twitch = Twitch::new(
            Endpoints::default(),
            client_id,
            credentials::twitch_store(),
            bus.clone(),
            tauri::async_runtime::handle().inner().clone(),
        )?;
        Ok(Self {
            bus,
            twitch,
            feed: Feed::default(),
            started: Instant::now(),
            storage,
            settings: RwLock::new(settings),
            twitch_config: RwLock::new(config),
            meter: Mutex::new(Meter::new()?),
        })
    }

    pub fn start_twitch(&self) {
        if self.twitch_config().enabled {
            self.twitch.connect();
        } else {
            self.twitch.disconnect();
        }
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

    pub fn twitch_config(&self) -> TwitchConfig {
        self.twitch_config.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn save_twitch_config(&self, new: TwitchConfig) -> Result<()> {
        let mut current = self.twitch_config.write().unwrap_or_else(PoisonError::into_inner);
        self.storage.set(TWITCH_KEY, &serde_json::to_string(&new)?)?;
        *current = new;
        Ok(())
    }

    pub fn meter(&self) -> MutexGuard<'_, Meter> {
        self.meter.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
