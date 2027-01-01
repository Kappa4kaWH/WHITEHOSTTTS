//! Перетворення сповіщень EventSub на єдиний формат.

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use sa_core::{
    bus::AppEvent,
    model::{
        Author, ChatMessage, ChatRemoval, HeldMessage, Platform, Removed, StreamEvent,
        StreamEventKind as Kind,
    },
};
use serde::Deserialize;
use serde_json::Value;

use crate::{Error, Result};

#[derive(Deserialize)]
struct Text {
    text: String,
    #[serde(default)]
    fragments: Vec<Fragment>,
}

#[derive(Deserialize)]
struct Fragment {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

impl Text {
    /// Емоції та гіфки не читаємо. У відповіді Twitch сам додає на початок «@кому».
    fn speech(&self, is_reply: bool) -> String {
        if self.fragments.is_empty() {
            return self.text.clone();
        }
        let addressee = is_reply && self.fragments[0].kind == "mention";
        self.fragments[usize::from(addressee)..]
            .iter()
            .filter(|f| matches!(f.kind.as_str(), "text" | "mention"))
            .map(|f| f.text.trim_start_matches('@'))
            .collect::<String>()
            .trim()
            .to_owned()
    }
}

#[derive(Deserialize)]
struct Badge {
    set_id: String,
}

#[derive(Deserialize)]
struct Cheer {
    bits: i64,
}

#[derive(Deserialize)]
struct Reply {
    parent_user_name: String,
}

#[derive(Deserialize)]
struct Chat {
    chatter_user_id: String,
    chatter_user_login: String,
    chatter_user_name: String,
    message_id: String,
    message: Text,
    badges: Vec<Badge>,
    cheer: Option<Cheer>,
    reply: Option<Reply>,
}

#[derive(Deserialize)]
struct Resub {
    cumulative_months: i64,
}

#[derive(Deserialize)]
struct SubGift {
    community_gift_id: Option<String>,
}

#[derive(Deserialize)]
struct CommunityGift {
    total: i64,
}

#[derive(Deserialize)]
struct Raid {
    user_name: String,
    viewer_count: i64,
}

#[derive(Deserialize)]
struct Notice {
    chatter_user_name: Option<String>,
    #[serde(default)]
    chatter_is_anonymous: bool,
    message_id: String,
    message: Text,
    notice_type: String,
    resub: Option<Resub>,
    sub_gift: Option<SubGift>,
    community_sub_gift: Option<CommunityGift>,
    raid: Option<Raid>,
}

#[derive(Deserialize)]
struct Follow {
    user_id: String,
    user_name: String,
}

#[derive(Deserialize)]
struct MessageDelete {
    message_id: String,
}

#[derive(Deserialize)]
struct UserClear {
    target_user_id: String,
}

#[derive(Deserialize)]
struct Hold {
    message_id: String,
    user_name: String,
    message: Text,
    reason: String,
}

#[derive(Deserialize)]
struct HoldUpdate {
    message_id: String,
}

pub(crate) fn convert(kind: &str, event: Value) -> Result<Vec<AppEvent>> {
    Ok(match kind {
        "channel.chat.message" => chat(read(event)?),
        "channel.chat.notification" => notice(read(event)?).into_iter().collect(),
        "channel.follow" => {
            let Follow { user_id, user_name } = read(event)?;
            vec![stream(format!("follow-{user_id}-{}", now()), Kind::Follow, Some(user_name))]
        }
        "channel.chat.message_delete" => {
            vec![removal(Removed::Message(read::<MessageDelete>(event)?.message_id))]
        }
        "channel.chat.clear_user_messages" => {
            vec![removal(Removed::User(read::<UserClear>(event)?.target_user_id))]
        }
        "channel.chat.clear" => vec![removal(Removed::All)],
        "automod.message.hold" => {
            let hold: Hold = read(event)?;
            vec![AppEvent::Held(Arc::new(HeldMessage {
                platform: Platform::Twitch,
                id: hold.message_id,
                user_name: hold.user_name,
                text: hold.message.text,
                reason: hold.reason,
                received_at: now(),
            }))]
        }
        "automod.message.update" => {
            vec![AppEvent::HeldResolved(read::<HoldUpdate>(event)?.message_id)]
        }
        other => {
            tracing::debug!(kind = other, "ignored twitch event");
            vec![]
        }
    })
}

fn chat(m: Chat) -> Vec<AppEvent> {
    let badge = |name: &str| m.badges.iter().any(|b| b.set_id == name);
    let message = ChatMessage {
        platform: Platform::Twitch,
        author: Author {
            id: m.chatter_user_id,
            login: m.chatter_user_login,
            name: m.chatter_user_name.clone(),
            is_owner: badge("broadcaster"),
            is_moderator: badge("moderator") || badge("lead_moderator"),
            is_subscriber: badge("subscriber") || badge("founder"),
        },
        id: m.message_id.clone(),
        speech: m.message.speech(m.reply.is_some()),
        text: m.message.text.clone(),
        reply_to: m.reply.map(|r| r.parent_user_name),
        received_at: now(),
    };
    let mut events = vec![AppEvent::Chat(Arc::new(message))];
    if let Some(Cheer { bits }) = m.cheer {
        events.push(AppEvent::Stream(Arc::new(StreamEvent {
            platform: Platform::Twitch,
            id: format!("bits-{}", m.message_id),
            kind: Kind::Bits,
            user_name: Some(m.chatter_user_name),
            amount: Some(bits),
            currency: None,
            message: Some(m.message.text),
            received_at: now(),
        })));
    }
    events
}

fn notice(n: Notice) -> Option<AppEvent> {
    let mut user = n.chatter_user_name.filter(|_| !n.chatter_is_anonymous);
    let (kind, amount) = match n.notice_type.as_str() {
        "sub" => (Kind::Subscription, None),
        "resub" => (Kind::Resubscription, n.resub.map(|r| r.cumulative_months)),
        // Частина масового подарунка: його вже порахувала подія community_sub_gift.
        "sub_gift" if n.sub_gift.is_some_and(|g| g.community_gift_id.is_some()) => return None,
        "sub_gift" => (Kind::GiftSubscription, Some(1)),
        "community_sub_gift" => (Kind::GiftSubscription, n.community_sub_gift.map(|g| g.total)),
        "gift_paid_upgrade" | "prime_paid_upgrade" => (Kind::Subscription, None),
        "raid" => {
            let raid = n.raid?;
            user = Some(raid.user_name);
            (Kind::Raid, Some(raid.viewer_count))
        }
        _ => return None,
    };
    Some(AppEvent::Stream(Arc::new(StreamEvent {
        platform: Platform::Twitch,
        id: n.message_id,
        kind,
        user_name: user,
        amount,
        currency: None,
        message: Some(n.message.text).filter(|t| !t.is_empty()),
        received_at: now(),
    })))
}

fn stream(id: String, kind: Kind, user_name: Option<String>) -> AppEvent {
    AppEvent::Stream(Arc::new(StreamEvent {
        platform: Platform::Twitch,
        id,
        kind,
        user_name,
        amount: None,
        currency: None,
        message: None,
        received_at: now(),
    }))
}

fn removal(removed: Removed) -> AppEvent {
    AppEvent::Removal(Arc::new(ChatRemoval { platform: Platform::Twitch, removed }))
}

fn read<T: serde::de::DeserializeOwned>(event: Value) -> Result<T> {
    serde_json::from_value(event).map_err(|e| Error::Protocol(e.to_string()))
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(extra: Value) -> Value {
        let mut event = json!({
            "chatter_user_id": "4145994", "chatter_user_login": "viewer32", "chatter_user_name": "Глядач",
            "message_id": "m1", "message": { "text": "Слава Україні", "fragments": [] },
            "badges": [{ "set_id": "moderator", "id": "1", "info": "" }, { "set_id": "subscriber", "id": "12", "info": "16" }],
            "cheer": null, "reply": null,
        });
        for (k, v) in extra.as_object().unwrap() {
            event[k] = v.clone();
        }
        event
    }

    fn notification(kind: &str, extra: Value) -> Vec<AppEvent> {
        let mut event = json!({
            "chatter_user_id": "1", "chatter_user_login": "viewer", "chatter_user_name": "Viewer",
            "chatter_is_anonymous": false, "message_id": "n1", "message": { "text": "", "fragments": [] },
            "notice_type": kind, "resub": null, "sub_gift": null, "community_sub_gift": null, "raid": null,
        });
        for (k, v) in extra.as_object().unwrap() {
            event[k] = v.clone();
        }
        convert("channel.chat.notification", event).unwrap()
    }

    fn only(events: Vec<AppEvent>) -> Arc<StreamEvent> {
        match events.as_slice() {
            [AppEvent::Stream(e)] => e.clone(),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chat_keeps_text_and_roles() {
        let events = convert("channel.chat.message", message(json!({}))).unwrap();
        let [AppEvent::Chat(m)] = events.as_slice() else { panic!("{events:?}") };
        assert_eq!((m.text.as_str(), m.author.login.as_str()), ("Слава Україні", "viewer32"));
        assert!(m.author.is_moderator && m.author.is_subscriber && !m.author.is_owner);
    }

    #[test]
    fn speech_skips_emotes_and_the_addressee() {
        let part = |kind: &str, text: &str| json!({ "type": kind, "text": text });
        let fragments = json!([
            part("mention", "@Оля"),
            part("text", " привіт "),
            part("emote", "Kappa"),
            part("text", " і "),
            part("mention", "@Ігор")
        ]);
        let event = message(
            json!({ "message": { "text": "@Оля привіт Kappa і @Ігор", "fragments": fragments },
            "reply": { "parent_user_name": "Оля" } }),
        );
        let events = convert("channel.chat.message", event).unwrap();
        let [AppEvent::Chat(m)] = events.as_slice() else { panic!("{events:?}") };
        assert_eq!(m.speech, "привіт  і Ігор");
    }

    #[test]
    fn held_message_appears_and_is_resolved() {
        let hold = json!({ "message_id": "h1", "user_id": "1", "user_name": "Глядач", "reason": "automod",
            "message": { "text": "погане", "fragments": [] }, "automod": { "category": "aggression", "level": 1 } });
        let events = convert("automod.message.hold", hold).unwrap();
        assert!(
            matches!(events.as_slice(), [AppEvent::Held(m)] if m.id == "h1" && m.text == "погане")
        );
        let done = json!({ "message_id": "h1", "status": "approved" });
        let events = convert("automod.message.update", done).unwrap();
        assert!(matches!(events.as_slice(), [AppEvent::HeldResolved(id)] if id == "h1"));
    }

    #[test]
    fn cheer_is_both_message_and_event() {
        let events =
            convert("channel.chat.message", message(json!({ "cheer": { "bits": 100 } }))).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(only(events[1..].to_vec()).amount, Some(100));
    }

    #[test]
    fn subscription_notices() {
        assert_eq!(only(notification("sub", json!({}))).kind, Kind::Subscription);
        let resub = only(notification("resub", json!({ "resub": { "cumulative_months": 10 } })));
        assert_eq!((resub.kind.clone(), resub.amount), (Kind::Resubscription, Some(10)));
    }

    #[test]
    fn mass_gift_is_counted_once() {
        let total = notification(
            "community_sub_gift",
            json!({ "community_sub_gift": { "id": "g", "total": 5 } }),
        );
        assert_eq!(only(total).amount, Some(5));
        let part = json!({ "sub_gift": { "community_gift_id": "g" } });
        assert!(notification("sub_gift", part).is_empty());
        let single = json!({ "sub_gift": { "community_gift_id": null } });
        assert_eq!(only(notification("sub_gift", single)).amount, Some(1));
    }

    #[test]
    fn anonymous_gifter_has_no_name() {
        let event = json!({ "chatter_is_anonymous": true, "chatter_user_name": "AnAnonymousGifter",
            "community_sub_gift": { "total": 2 } });
        assert_eq!(only(notification("community_sub_gift", event)).user_name, None);
    }

    #[test]
    fn raid_names_the_raider() {
        let raid = json!({ "raid": { "user_name": "Raider", "viewer_count": 42 } });
        let event = only(notification("raid", raid));
        assert_eq!((event.user_name.as_deref(), event.amount), (Some("Raider"), Some(42)));
    }

    #[test]
    fn announcements_and_unknown_types_are_ignored() {
        assert!(notification("announcement", json!({})).is_empty());
        assert!(convert("channel.something.new", json!({})).unwrap().is_empty());
    }

    #[test]
    fn broken_payload_is_an_error() {
        assert!(matches!(convert("channel.chat.message", json!({})), Err(Error::Protocol(_))));
    }
}
