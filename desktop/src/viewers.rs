//! Учасники чату та імена, якими їх називає озвучування.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use sa_core::{
    Result,
    bus::AppEvent,
    model::{ChatMessage, Platform},
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::AppState;

const MAX_SEEN: usize = 5000;
const MAX_SPOKEN_CHARS: usize = 50;

type Key = (Platform, String);

/// Збережене ім'я для озвучування.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpokenName {
    pub platform: Platform,
    pub id: String,
    pub login: String,
    pub name: String,
    pub spoken: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewer {
    platform: Platform,
    id: String,
    login: String,
    name: String,
    is_owner: bool,
    is_moderator: bool,
    is_subscriber: bool,
    /// Скільки повідомлень надійшло від запуску програми.
    messages: u32,
    last_at: Option<i64>,
    spoken: Option<String>,
}

#[derive(Default)]
struct Lists {
    seen: HashMap<Key, Viewer>,
    names: HashMap<Key, SpokenName>,
}

pub struct Viewers(Mutex<Lists>);

impl Viewers {
    pub fn new(names: Vec<SpokenName>) -> Self {
        let names = names.into_iter().map(|n| ((n.platform, n.id.clone()), n)).collect();
        Self(Mutex::new(Lists { seen: HashMap::new(), names }))
    }

    fn lists(&self) -> MutexGuard<'_, Lists> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn record(&self, message: &ChatMessage) {
        let mut lists = self.lists();
        let author = &message.author;
        let key = (message.platform, author.id.clone());
        let messages = lists.seen.get(&key).map_or(0, |v| v.messages);
        if messages == 0 && lists.seen.len() >= MAX_SEEN {
            let oldest = lists.seen.iter().min_by_key(|(_, v)| v.last_at).map(|(k, _)| k.clone());
            oldest.and_then(|key| lists.seen.remove(&key));
        }
        let viewer = Viewer {
            platform: message.platform,
            id: author.id.clone(),
            login: author.login.clone(),
            name: author.name.clone(),
            is_owner: author.is_owner,
            is_moderator: author.is_moderator,
            is_subscriber: author.is_subscriber,
            messages: messages.saturating_add(1),
            last_at: Some(message.received_at),
            spoken: None,
        };
        lists.seen.insert(key, viewer);
    }

    /// Хто писав останнім, той перший. Далі ті, хто має власне ім'я, але ще не писав.
    fn list(&self) -> Vec<Viewer> {
        let lists = self.lists();
        let mut viewers: Vec<_> = lists.seen.values().cloned().collect();
        for viewer in &mut viewers {
            let key = (viewer.platform, viewer.id.clone());
            viewer.spoken = lists.names.get(&key).map(|n| n.spoken.clone());
        }
        viewers.extend(lists.names.iter().filter(|(key, _)| !lists.seen.contains_key(key)).map(
            |(_, n)| Viewer {
                platform: n.platform,
                id: n.id.clone(),
                login: n.login.clone(),
                name: n.name.clone(),
                is_owner: false,
                is_moderator: false,
                is_subscriber: false,
                messages: 0,
                last_at: None,
                spoken: Some(n.spoken.clone()),
            },
        ));
        viewers.sort_by(|a, b| b.last_at.cmp(&a.last_at).then_with(|| a.name.cmp(&b.name)));
        viewers
    }

    /// Порожнє ім'я повертає звичайне. Результат треба зберегти.
    fn set_name(&self, mut name: SpokenName) -> Vec<SpokenName> {
        name.spoken = name.spoken.trim().chars().take(MAX_SPOKEN_CHARS).collect();
        let mut lists = self.lists();
        let key = (name.platform, name.id.clone());
        if name.spoken.is_empty() {
            lists.names.remove(&key);
        } else {
            lists.names.insert(key, name);
        }
        lists.names.values().cloned().collect()
    }

    /// Ім'я для озвучування. Події не містять ID, тому там шукаємо за назвою акаунта.
    pub fn spoken(&self, event: &AppEvent) -> Option<String> {
        let lists = self.lists();
        let found = match event {
            AppEvent::Chat(m) => lists.names.get(&(m.platform, m.author.id.clone())),
            AppEvent::Stream(e) => {
                let name = e.user_name.as_deref()?;
                lists.names.values().find(|n| n.platform == e.platform && n.name == name)
            }
            _ => None,
        };
        found.map(|n| n.spoken.clone())
    }
}

#[tauri::command(async)]
pub fn viewers_list(state: State<'_, AppState>) -> Vec<Viewer> {
    state.viewers.list()
}

#[tauri::command(async)]
pub fn viewers_set_name(state: State<'_, AppState>, name: SpokenName) -> Result<()> {
    state.save_spoken_names(&state.viewers.set_name(name)).inspect_err(|error| {
        tracing::error!(%error, "spoken names were not saved");
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use sa_core::model::{Author, StreamEvent, StreamEventKind};

    fn message(id: &str, platform: Platform, at: i64) -> ChatMessage {
        ChatMessage {
            platform,
            id: at.to_string(),
            author: Author {
                id: id.into(),
                login: id.into(),
                name: format!("Ім'я {id}"),
                is_owner: false,
                is_moderator: false,
                is_subscriber: false,
            },
            text: String::new(),
            speech: String::new(),
            reply_to: None,
            received_at: at,
        }
    }

    fn named(id: &str, spoken: &str) -> SpokenName {
        SpokenName {
            platform: Platform::Twitch,
            id: id.into(),
            login: id.into(),
            name: format!("Ім'я {id}"),
            spoken: spoken.into(),
        }
    }

    #[test]
    fn names_belong_to_one_account_on_one_platform() {
        let viewers = Viewers::new(vec![]);
        assert_eq!(viewers.set_name(named("1", "  Сашко ")).len(), 1);
        let spoken =
            |platform| viewers.spoken(&AppEvent::Chat(Arc::new(message("1", platform, 1))));
        assert_eq!(spoken(Platform::Twitch).as_deref(), Some("Сашко"));
        assert_eq!(spoken(Platform::Youtube), None);
        let event = AppEvent::Stream(Arc::new(StreamEvent {
            platform: Platform::Twitch,
            id: "e".into(),
            kind: StreamEventKind::Follow,
            user_name: Some("Ім'я 1".into()),
            amount: None,
            currency: None,
            message: None,
            received_at: 0,
        }));
        assert_eq!(viewers.spoken(&event).as_deref(), Some("Сашко"));
        assert!(viewers.set_name(named("1", " ")).is_empty());
        assert_eq!(spoken(Platform::Twitch), None);
    }

    #[test]
    fn list_counts_messages_and_keeps_saved_names() {
        let viewers = Viewers::new(vec![named("1", "Сашко"), named("9", "Давній")]);
        for (id, at) in [("1", 1), ("2", 2), ("1", 3)] {
            viewers.record(&message(id, Platform::Twitch, at));
        }
        let list: Vec<_> =
            viewers.list().into_iter().map(|v| (v.id, v.messages, v.spoken)).collect();
        let expected = [("1", 2, Some("Сашко")), ("2", 1, None), ("9", 0, Some("Давній"))]
            .map(|(id, count, spoken)| (id.to_owned(), count, spoken.map(str::to_owned)));
        assert_eq!(list, expected);
    }

    #[test]
    fn memory_is_limited() {
        let viewers = Viewers::new(vec![]);
        for at in 0..=MAX_SEEN {
            let at = i64::try_from(at).unwrap_or_default();
            viewers.record(&message(&at.to_string(), Platform::Twitch, at));
        }
        let list = viewers.list();
        assert_eq!((list.len(), list.last().map(|v| v.id.as_str())), (MAX_SEEN, Some("1")));
    }
}
