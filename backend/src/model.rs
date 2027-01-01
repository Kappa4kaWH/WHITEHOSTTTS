//! Єдиний формат повідомлень і подій для всіх платформ.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Twitch,
    Youtube,
    Kick,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub id: String,
    pub name: String,
    pub is_owner: bool,
    pub is_moderator: bool,
    pub is_subscriber: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub platform: Platform,
    pub id: String,
    pub author: Author,
    pub text: String,
    /// Мілісекунди Unix.
    pub received_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamEventKind {
    Follow,
    Subscription,
    Resubscription,
    GiftSubscription,
    SuperChat,
    SuperSticker,
    Bits,
    Kicks,
    Raid,
    Membership,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamEvent {
    pub platform: Platform,
    pub id: String,
    pub kind: StreamEventKind,
    pub user_name: Option<String>,
    /// Кількість або сума в найменших одиницях валюти.
    pub amount: Option<i64>,
    pub currency: Option<String>,
    pub message: Option<String>,
    pub received_at: i64,
}
