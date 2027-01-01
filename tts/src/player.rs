//! Черга озвучування. Синтез і відтворення йдуть в окремому потоці.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use sa_core::{
    bus::AppEvent,
    model::{ChatRemoval, Platform, Removed},
};
use serde::Serialize;
use tokio::sync::watch;

use crate::{Engine, Error, Result, SAMPLE_RATE, Settings, audio::Playback, normalize};

/// У швидкому чаті відставати не можна: найстаріші фрази відкидаємо.
const MAX_QUEUE: usize = 30;
const POLL: Duration = Duration::from_millis(40);
/// Запас, після якого вважаємо, що пристрій завис.
const STUCK: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    pub paused: bool,
    /// Що звучить зараз.
    pub current: Option<String>,
    pub queued: usize,
    pub error: Option<Error>,
}

struct Item {
    phrase: String,
    /// Платформа, ID повідомлення, ID автора.
    source: Option<(Platform, String, String)>,
    /// Пробна фраза звучить і тоді, коли озвучування вимкнено.
    test: bool,
}

impl Item {
    fn is_hit(&self, removal: &ChatRemoval) -> bool {
        self.source.as_ref().is_some_and(|(platform, message, user)| {
            *platform == removal.platform
                && match &removal.removed {
                    Removed::Message(id) => id == message,
                    Removed::User(id) => id == user,
                    Removed::All => true,
                }
        })
    }
}

struct State {
    settings: Settings,
    queue: VecDeque<Item>,
    current: Option<Item>,
    /// Поточну фразу треба обірвати.
    skip: bool,
    paused: bool,
    closing: bool,
    error: Option<Error>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    status: watch::Sender<Status>,
}

pub struct Tts(Arc<Shared>);

impl Tts {
    pub fn start(assets: PathBuf, settings: Settings) -> Result<Self> {
        let settings = settings.sanitized();
        let status = Status {
            enabled: settings.enabled,
            paused: false,
            current: None,
            queued: 0,
            error: None,
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                settings,
                queue: VecDeque::new(),
                current: None,
                skip: false,
                paused: false,
                closing: false,
                error: None,
            }),
            wake: Condvar::new(),
            status: watch::Sender::new(status),
        });
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("tts".into())
            .spawn(move || worker.run(&assets))
            .map_err(|e| Error::Engine(e.to_string()))?;
        Ok(Self(shared))
    }

    pub fn status(&self) -> watch::Receiver<Status> {
        self.0.status.subscribe()
    }

    pub fn settings(&self) -> Settings {
        self.0.lock().settings.clone()
    }

    pub fn configure(&self, settings: Settings) {
        self.0.change(|state| {
            state.settings = settings.sanitized();
            state.error = None;
            if !state.settings.enabled {
                state.queue.retain(|item| item.test);
                state.skip = state.current.as_ref().is_some_and(|item| !item.test);
            }
        });
    }

    pub fn handle(&self, event: &AppEvent, spoken: Option<&str>) {
        let mut state = self.0.lock();
        let item = match event {
            AppEvent::Removal(removal) => {
                state.queue.retain(|item| !item.is_hit(removal));
                if state.current.as_ref().is_some_and(|item| item.is_hit(removal)) {
                    state.skip = true;
                }
                return self.0.changed(state);
            }
            _ if !state.settings.enabled => return,
            AppEvent::Chat(m) => state.settings.message(m, spoken).map(|phrase| Item {
                phrase,
                source: Some((m.platform, m.id.clone(), m.author.id.clone())),
                test: false,
            }),
            AppEvent::Stream(e) => state.settings.event(e, spoken).map(|phrase| Item {
                phrase,
                source: None,
                test: false,
            }),
            AppEvent::Held(_) | AppEvent::HeldResolved(_) => None,
        };
        let Some(item) = item else { return };
        if state.queue.len() == MAX_QUEUE {
            state.queue.pop_front();
        }
        state.queue.push_back(item);
        self.0.changed(state);
    }

    /// Озвучує довільний текст поза чергою.
    pub fn test(&self, text: &str) -> Result<()> {
        let phrase = normalize(text);
        if phrase.is_empty() {
            return Err(Error::Empty);
        }
        self.0.change(|state| {
            state.paused = false;
            state.queue.push_front(Item { phrase, source: None, test: true });
        });
        Ok(())
    }

    pub fn skip(&self) {
        self.0.change(|state| state.skip = state.current.is_some());
    }

    pub fn clear(&self) {
        self.0.change(|state| {
            state.queue.clear();
            state.skip = state.current.is_some();
        });
    }

    pub fn set_paused(&self, paused: bool) {
        self.0.change(|state| state.paused = paused);
    }
}

impl Drop for Tts {
    fn drop(&mut self) {
        self.0.change(|state| {
            state.closing = true;
            state.skip = true;
        });
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, edit: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        edit(&mut state);
        self.changed(state);
    }

    fn changed(&self, state: MutexGuard<'_, State>) {
        let status = Status {
            enabled: state.settings.enabled,
            paused: state.paused,
            current: state.current.as_ref().map(|item| item.phrase.clone()),
            queued: state.queue.len(),
            error: state.error.clone(),
        };
        self.status.send_if_modified(|old| {
            let differs = *old != status;
            *old = status;
            differs
        });
        drop(state);
        self.wake.notify_all();
    }

    fn run(&self, assets: &Path) {
        let mut engine = None;
        loop {
            let mut state = self.lock();
            loop {
                if state.closing {
                    return;
                }
                if !state.paused && !state.queue.is_empty() {
                    break;
                }
                // Вимкнене озвучування не тримає модель у пам'яті.
                if !state.settings.enabled {
                    engine = None;
                }
                state = self.wake.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
            let Some(item) = state.queue.pop_front() else { continue };
            let phrase = item.phrase.clone();
            let settings = state.settings.clone();
            state.current = Some(item);
            state.skip = false;
            self.changed(state);

            let result = self.speak(&mut engine, assets, &phrase, &settings);
            if let Err(error) = &result {
                tracing::error!(%error, "phrase was not spoken");
            }
            self.change(|state| {
                state.current = None;
                state.skip = false;
                state.error = result.err();
            });
        }
    }

    fn speak(
        &self,
        engine: &mut Option<Engine>,
        assets: &Path,
        phrase: &str,
        settings: &Settings,
    ) -> Result<()> {
        let engine = match engine {
            Some(engine) => engine,
            None => engine.insert(Engine::load(assets)?),
        };
        let samples = engine.synthesize(phrase, settings.voice, settings.speed)?;
        let length = Duration::from_secs_f32(samples.len() as f32 / SAMPLE_RATE as f32);
        if self.lock().skip {
            return Ok(());
        }
        let playback = Playback::start(samples, settings.device.as_deref(), settings.volume)?;
        let mut left = length + STUCK;
        let mut tick = Instant::now();
        while !playback.finished() {
            let state = self.lock();
            if state.skip {
                break;
            }
            let paused = state.paused;
            playback.update(state.settings.volume, paused);
            drop(state);
            std::thread::sleep(POLL);
            let passed = tick.elapsed();
            tick = Instant::now();
            if !paused {
                left = left.checked_sub(passed).ok_or(Error::NoDevice)?;
            }
        }
        Ok(())
    }
}
