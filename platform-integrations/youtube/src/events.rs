//! Перетворення повідомлень YouTube на єдиний формат.

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use sa_core::{
    bus::AppEvent,
    model::{
        Author, ChatMessage, ChatRemoval, Platform, Removed, StreamEvent, StreamEventKind as Kind,
    },
};
use serde_json::Value;

const MICROS_PER_HUNDREDTH: i64 = 10_000;

/// `history`: повідомлення були в чаті ще до підключення. Їх показуємо, але не озвучуємо,
/// а старі події не повторюємо.
pub(crate) fn convert(item: &Value, history: bool) -> Vec<AppEvent> {
    let snippet = &item["snippet"];
    let text = |value: &Value| value.as_str().unwrap_or_default().trim().to_owned();
    let note = |value: &Value| Some(text(value)).filter(|t| !t.is_empty());
    let money = |details: &Value| {
        let micros = details["amountMicros"].as_str().and_then(|v| v.parse::<i64>().ok());
        (micros.map(|m| m / MICROS_PER_HUNDREDTH), note(&details["currency"]))
    };

    let (kind, amount, currency, message) = match snippet["type"].as_str().unwrap_or_default() {
        "textMessageEvent" => {
            let body = text(&snippet["textMessageDetails"]["messageText"]);
            let speech = if history { String::new() } else { speech(&body) };
            return chat(item, body, speech).into_iter().collect();
        }
        "messageDeletedEvent" => {
            return removal(
                &snippet["messageDeletedDetails"]["deletedMessageId"],
                Removed::Message,
            );
        }
        "messageRetractedEvent" => {
            let id = &snippet["messageRetractedDetails"]["retractedMessageId"];
            return removal(id, Removed::Message);
        }
        "tombstone" => return removal(&item["id"], Removed::Message),
        "userBannedEvent" => {
            let user = &snippet["userBannedDetails"]["bannedUserDetails"]["channelId"];
            return removal(user, Removed::User);
        }
        "superChatEvent" => {
            let details = &snippet["superChatDetails"];
            let (amount, currency) = money(details);
            (Kind::SuperChat, amount, currency, note(&details["userComment"]))
        }
        "superStickerEvent" => {
            let (amount, currency) = money(&snippet["superStickerDetails"]);
            (Kind::SuperSticker, amount, currency, None)
        }
        "newSponsorEvent" => (Kind::Membership, None, None, None),
        "memberMilestoneChatEvent" => {
            let details = &snippet["memberMilestoneChatDetails"];
            let months = details["memberMonth"].as_i64();
            (Kind::Membership, months, None, note(&details["userComment"]))
        }
        "membershipGiftingEvent" => {
            let count = snippet["membershipGiftingDetails"]["giftMembershipsCount"].as_i64();
            (Kind::GiftSubscription, count, None, None)
        }
        "giftEvent" => {
            let details = &snippet["giftDetails"];
            (Kind::Other("gift".into()), None, None, note(&details["giftName"]))
        }
        _ => return vec![],
    };

    let mut events = Vec::new();
    // Коментар до Super Chat видно і в чаті. Озвучить його сама подія.
    if let Some(comment) = message.clone().filter(|_| !matches!(kind, Kind::Other(_))) {
        events.extend(chat(item, comment, String::new()));
    }
    if !history && let Some(id) = item["id"].as_str() {
        events.push(AppEvent::Stream(Arc::new(StreamEvent {
            platform: Platform::Youtube,
            id: id.to_owned(),
            kind,
            user_name: note(&item["authorDetails"]["displayName"]).map(|n| plain_name(&n)),
            amount,
            currency,
            message,
            received_at: now(),
        })));
    }
    events
}

fn chat(item: &Value, text: String, speech: String) -> Option<AppEvent> {
    let author = &item["authorDetails"];
    let flag = |name: &str| author[name].as_bool().unwrap_or_default();
    let (id, channel) = (item["id"].as_str()?, author["channelId"].as_str()?);
    Some(AppEvent::Chat(Arc::new(ChatMessage {
        platform: Platform::Youtube,
        id: id.to_owned(),
        author: Author {
            id: channel.to_owned(),
            login: String::new(),
            name: plain_name(author["displayName"].as_str().unwrap_or("YouTube")),
            is_owner: flag("isChatOwner"),
            is_moderator: flag("isChatModerator"),
            is_subscriber: flag("isChatSponsor"),
        },
        text,
        speech,
        reply_to: None,
        received_at: now(),
    })))
}

fn removal(id: &Value, scope: impl Fn(String) -> Removed) -> Vec<AppEvent> {
    let removed = id.as_str().map(|id| scope(id.to_owned()));
    removed
        .map(|removed| {
            AppEvent::Removal(Arc::new(ChatRemoval { platform: Platform::Youtube, removed }))
        })
        .into_iter()
        .collect()
}

fn plain_name(name: &str) -> String {
    name.trim_start_matches('@').to_owned()
}

/// Власні емоції YouTube надсилає як `:назва:`. Їх не читаємо.
fn speech(text: &str) -> String {
    let is_emoji = |word: &str| {
        word.len() > 2
            && word.starts_with(':')
            && word.ends_with(':')
            && !word.contains(char::is_whitespace)
    };
    text.split_whitespace()
        .filter(|word| !is_emoji(word))
        .map(|word| word.trim_start_matches('@'))
        .collect::<Vec<_>>()
        .join(" ")
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(snippet: Value) -> Value {
        json!({
            "id": "m1", "snippet": snippet,
            "authorDetails": { "channelId": "UC1", "displayName": "@Оля", "isChatSponsor": true },
        })
    }

    #[test]
    fn text_is_spoken_without_emoji_but_history_is_silent() {
        let item = item(json!({
            "type": "textMessageEvent",
            "textMessageDetails": { "messageText": ":yt: Привіт @Ігор :face-blue:" },
        }));
        for (history, spoken) in [(false, "Привіт Ігор"), (true, "")] {
            let events = convert(&item, history);
            let [AppEvent::Chat(message)] = events.as_slice() else { panic!("{events:?}") };
            assert_eq!((message.author.name.as_str(), message.speech.as_str()), ("Оля", spoken));
            assert!(message.author.is_subscriber);
        }
    }

    #[test]
    fn super_chat_is_both_event_and_silent_message() {
        let item = item(json!({
            "type": "superChatEvent",
            "superChatDetails": { "amountMicros": "50000000", "currency": "UAH", "userComment": "Тримай" },
        }));
        let events = convert(&item, false);
        let [AppEvent::Chat(message), AppEvent::Stream(event)] = events.as_slice() else {
            panic!("{events:?}")
        };
        assert_eq!((message.text.as_str(), message.speech.as_str()), ("Тримай", ""));
        assert_eq!((event.amount, event.currency.as_deref()), (Some(5000), Some("UAH")));
        assert!(matches!(convert(&item, true).as_slice(), [AppEvent::Chat(_)]));
    }

    #[test]
    fn moderation_removes_messages() {
        let ban = json!({ "type": "userBannedEvent", "userBannedDetails": { "bannedUserDetails": { "channelId": "UC2" } } });
        let delete = json!({ "type": "messageDeletedEvent", "messageDeletedDetails": { "deletedMessageId": "m0" } });
        for (snippet, expected) in
            [(ban, Removed::User("UC2".into())), (delete, Removed::Message("m0".into()))]
        {
            let events = convert(&item(snippet), false);
            let [AppEvent::Removal(removal)] = events.as_slice() else { panic!("{events:?}") };
            assert_eq!(removal.removed, expected);
        }
    }
}
