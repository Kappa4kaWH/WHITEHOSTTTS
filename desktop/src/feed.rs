use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};

use sa_core::{
    bus::AppEvent,
    model::{ChatMessage, HeldMessage, Removed, StreamEvent},
};
use serde::Serialize;

const MAX_MESSAGES: usize = 1000;
const MAX_EVENTS: usize = 500;
const MAX_HELD: usize = 100;

/// Обмежена історія в пам'яті. Живе довше за вікно.
#[derive(Default)]
pub struct Feed(Mutex<Lists>);

#[derive(Default)]
struct Lists {
    messages: VecDeque<Arc<ChatMessage>>,
    events: VecDeque<Arc<StreamEvent>>,
    held: VecDeque<Arc<HeldMessage>>,
}

#[derive(Serialize)]
pub struct Snapshot {
    messages: Vec<Arc<ChatMessage>>,
    events: Vec<Arc<StreamEvent>>,
    held: Vec<Arc<HeldMessage>>,
}

impl Feed {
    pub fn record(&self, event: &AppEvent) {
        let mut lists = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match event {
            AppEvent::Chat(message) => push(&mut lists.messages, message, MAX_MESSAGES),
            AppEvent::Stream(event) => push(&mut lists.events, event, MAX_EVENTS),
            AppEvent::Held(held) => push(&mut lists.held, held, MAX_HELD),
            AppEvent::HeldResolved(id) => lists.held.retain(|m| m.id != *id),
            AppEvent::Removal(removal) => lists.messages.retain(|m| {
                m.platform != removal.platform
                    || match &removal.removed {
                        Removed::Message(id) => m.id != *id,
                        Removed::User(id) => m.author.id != *id,
                        Removed::All => false,
                    }
            }),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let lists = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Snapshot {
            messages: lists.messages.iter().cloned().collect(),
            events: lists.events.iter().cloned().collect(),
            held: lists.held.iter().cloned().collect(),
        }
    }
}

fn push<T>(list: &mut VecDeque<Arc<T>>, item: &Arc<T>, max: usize) {
    if list.len() == max {
        list.pop_front();
    }
    list.push_back(item.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    use sa_core::model::{Author, ChatRemoval, Platform};

    fn message(id: usize, user: &str) -> AppEvent {
        AppEvent::Chat(Arc::new(ChatMessage {
            platform: Platform::Twitch,
            id: id.to_string(),
            author: Author {
                id: user.into(),
                login: user.into(),
                name: user.into(),
                is_owner: false,
                is_moderator: false,
                is_subscriber: false,
            },
            text: String::new(),
            speech: String::new(),
            reply_to: None,
            received_at: 0,
        }))
    }

    #[test]
    fn keeps_only_the_newest() {
        let feed = Feed::default();
        (0..MAX_MESSAGES + 5).for_each(|i| feed.record(&message(i, "a")));
        let messages = feed.snapshot().messages;
        assert_eq!((messages.len(), messages[0].id.as_str()), (MAX_MESSAGES, "5"));
    }

    #[test]
    fn removal_hides_messages() {
        let feed = Feed::default();
        for (id, user) in [(1, "a"), (2, "b"), (3, "a"), (4, "c")] {
            feed.record(&message(id, user));
        }
        for removed in [Removed::User("a".into()), Removed::Message("2".into())] {
            feed.record(&AppEvent::Removal(Arc::new(ChatRemoval {
                platform: Platform::Twitch,
                removed,
            })));
        }
        let ids: Vec<_> = feed.snapshot().messages.iter().map(|m| m.id.clone()).collect();
        assert_eq!(ids, ["4"]);
    }
}
