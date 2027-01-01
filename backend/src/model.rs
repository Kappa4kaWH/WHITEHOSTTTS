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
    /// Незмінна латинська назва акаунта, якщо платформа її має.
    pub login: String,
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
    /// Текст для озвучування: без емоцій і без звертання у відповіді.
    #[serde(skip)]
    pub speech: String,
    /// Кому відповідають, якщо це відповідь.
    pub reply_to: Option<String>,
    /// Мілісекунди Unix.
    pub received_at: i64,
}

/// Що модератор прибрав із чату.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", content = "id", rename_all = "snake_case")]
pub enum Removed {
    Message(String),
    User(String),
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRemoval {
    pub platform: Platform,
    pub removed: Removed,
}

/// Повідомлення, яке платформа затримала до рішення модератора.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldMessage {
    pub platform: Platform,
    pub id: String,
    pub user_name: String,
    pub text: String,
    /// Код причини від платформи.
    pub reason: String,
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
    /// Кількість, а разом із `currency` сума в сотих частках валюти.
    pub amount: Option<i64>,
    pub currency: Option<String>,
    pub message: Option<String>,
    pub received_at: i64,
}
