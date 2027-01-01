//! Шина подій: один потік для чату, озвучування, журналу та інтерфейсу.
//!
//! Буфер обмежений. Повільний отримувач втрачає найстаріші події, а не з'їдає пам'ять.

use std::sync::Arc;

use serde::Serialize;
use tokio::sync::broadcast::{self, error::RecvError};

use crate::model::{ChatMessage, ChatRemoval, HeldMessage, StreamEvent};

const CAPACITY: usize = 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum AppEvent {
    Chat(Arc<ChatMessage>),
    Stream(Arc<StreamEvent>),
    Removal(Arc<ChatRemoval>),
    Held(Arc<HeldMessage>),
    /// Рішення щодо затриманого повідомлення вже ухвалено. Містить його ID.
    HeldResolved(String),
}

#[derive(Debug, Clone)]
pub struct EventBus {
    tx: broadcast::Sender<AppEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::with_capacity(CAPACITY)
    }
}

impl EventBus {
    pub fn with_capacity(capacity: usize) -> Self {
        Self { tx: broadcast::channel(capacity).0 }
    }

    /// Ніколи не блокує. Подія без отримувачів просто зникає.
    pub fn publish(&self, event: AppEvent) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> Subscription {
        Subscription { rx: self.tx.subscribe() }
    }
}

pub struct Subscription {
    rx: broadcast::Receiver<AppEvent>,
}

impl Subscription {
    /// Наступна подія або `None`, коли шину закрито.
    pub async fn next(&mut self) -> Option<AppEvent> {
        loop {
            match self.rx.recv().await {
                Ok(event) => return Some(event),
                Err(RecvError::Lagged(missed)) => {
                    tracing::warn!(missed, "subscriber is too slow, oldest events dropped");
                }
                Err(RecvError::Closed) => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Author, Platform};

    fn chat(id: usize) -> AppEvent {
        AppEvent::Chat(Arc::new(ChatMessage {
            platform: Platform::Twitch,
            id: id.to_string(),
            author: Author {
                id: "1".into(),
                login: "olena".into(),
                name: "Олена".into(),
                is_owner: false,
                is_moderator: false,
                is_subscriber: false,
            },
            text: "Привіт".into(),
            speech: "Привіт".into(),
            reply_to: None,
            received_at: 0,
        }))
    }

    fn id(event: Option<AppEvent>) -> String {
        match event {
            Some(AppEvent::Chat(m)) => m.id.clone(),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[tokio::test]
    async fn every_subscriber_gets_events_in_order() {
        let bus = EventBus::default();
        let (mut a, mut b) = (bus.subscribe(), bus.subscribe());
        bus.publish(chat(1));
        bus.publish(chat(2));
        for sub in [&mut a, &mut b] {
            assert_eq!(id(sub.next().await), "1");
            assert_eq!(id(sub.next().await), "2");
        }
    }

    #[tokio::test]
    async fn slow_subscriber_drops_oldest_and_continues() {
        let bus = EventBus::with_capacity(4);
        let mut slow = bus.subscribe();
        for i in 0..10 {
            bus.publish(chat(i));
        }
        assert_eq!(id(slow.next().await), "6");
    }

    #[tokio::test]
    async fn closed_bus_ends_subscription() {
        let bus = EventBus::default();
        let mut sub = bus.subscribe();
        drop(bus);
        assert!(sub.next().await.is_none());
    }

    #[test]
    fn publish_without_subscribers_is_harmless() {
        EventBus::default().publish(chat(1));
    }
}
