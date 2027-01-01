//! Що читати і якими словами.

use sa_core::model::{ChatMessage, StreamEvent, StreamEventKind as Kind};
use serde::{Deserialize, Serialize};

use crate::text::{normalize, shorten};

const COMMAND: &str = "!tts";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    Lada,
    Mykyta,
    Tetiana,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    /// Підписники, модератори та власник.
    Subscribers,
    /// Модератори та власник.
    Moderators,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub voice: Voice,
    /// 1.0 — звичайна швидкість.
    pub speed: f32,
    /// Від 0 до 1.
    pub volume: f32,
    /// Порожньо означає типовий пристрій Windows.
    pub device: Option<String>,
    pub audience: Audience,
    /// Читати лише повідомлення, що починаються з !tts.
    pub command_only: bool,
    pub read_names: bool,
    pub read_events: bool,
    pub max_length: usize,
    pub ignored_users: Vec<String>,
    /// Повідомлення з цими словами не читаємо.
    pub blocked_words: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let bots = ["nightbot", "streamelements", "streamlabs", "moobot", "fossabot", "wizebot"];
        Self {
            enabled: true,
            voice: Voice::Tetiana,
            speed: 1.0,
            volume: 0.8,
            device: None,
            audience: Audience::Everyone,
            command_only: false,
            read_names: true,
            read_events: true,
            max_length: 200,
            ignored_users: bots.map(str::to_owned).to_vec(),
            blocked_words: vec![],
        }
    }
}

impl Settings {
    /// Приводить значення до дозволених меж.
    pub fn sanitized(mut self) -> Self {
        let within = |value: f32, min, max, default| {
            if value.is_finite() { value.clamp(min, max) } else { default }
        };
        self.speed = within(self.speed, 0.6, 1.8, 1.0);
        self.volume = within(self.volume, 0.0, 1.0, 0.8);
        self.max_length = self.max_length.clamp(20, 500);
        for list in [&mut self.ignored_users, &mut self.blocked_words] {
            for item in list.iter_mut() {
                *item = item.trim().trim_start_matches('@').to_lowercase();
            }
            list.retain(|item| !item.is_empty());
            list.sort();
            list.dedup();
        }
        self
    }

    /// Готовий текст або `None`, якщо повідомлення читати не треба.
    /// `spoken`: ім'я, яке власник сам дав цьому глядачеві.
    pub fn message(&self, message: &ChatMessage, spoken: Option<&str>) -> Option<String> {
        let author = &message.author;
        let trusted = author.is_owner || author.is_moderator;
        let allowed = match self.audience {
            Audience::Everyone => true,
            Audience::Subscribers => trusted || author.is_subscriber,
            Audience::Moderators => trusted,
        };
        let ignored = self
            .ignored_users
            .iter()
            .any(|u| *u == author.login.to_lowercase() || *u == author.name.to_lowercase());
        let text = message.speech.trim();
        let (command, body) = split_command(text);
        // Решта команд із «!» призначена ботам.
        if !allowed
            || ignored
            || self.is_blocked(text)
            || (self.command_only && !command)
            || (!command && text.starts_with('!'))
        {
            return None;
        }
        let text = self.cut(body)?;
        let name = spoken.or(Some(&*author.name).filter(|name| !self.is_blocked(name)));
        Some(if self.read_names {
            match name.and_then(|name| self.cut(name)) {
                Some(name) => format!("{name} каже: {text}"),
                None => text,
            }
        } else {
            text
        })
    }

    pub fn event(&self, event: &StreamEvent, spoken: Option<&str>) -> Option<String> {
        if !self.read_events {
            return None;
        }
        let who = spoken
            .or(event.user_name.as_deref().filter(|name| !self.is_blocked(name)))
            .map(normalize)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "анонім".into());
        let amount = event.amount.unwrap_or_default();
        let what = match event.kind {
            Kind::Follow => "тепер стежить за каналом".into(),
            Kind::Subscription => "оформлює підписку".into(),
            Kind::Resubscription => format!("продовжує підписку. місяців разом: {amount}"),
            Kind::GiftSubscription => format!("дарує підписки. кількість: {amount}"),
            Kind::Bits => format!("надсилає біти. кількість: {amount}"),
            Kind::Raid => format!("приходить із рейдом. глядачів: {amount}"),
            Kind::SuperChat => format!("надсилає суперчат. {}", money(event)),
            Kind::SuperSticker => format!("надсилає суперстікер. {}", money(event)),
            Kind::Membership if amount > 1 => {
                format!("продовжує спонсорство. місяців разом: {amount}")
            }
            Kind::Membership => "стає спонсором каналу".into(),
            _ => "підтримує канал".into(),
        };
        // Текст до бітів уже прозвучить як звичайне повідомлення чату.
        let note = event
            .message
            .as_deref()
            .filter(|text| event.kind != Kind::Bits && !self.is_blocked(text))
            .and_then(|text| self.cut(text));
        Some(format!(
            "{who} {}.{}",
            normalize(&what),
            note.map_or(String::new(), |n| format!(" {n}"))
        ))
    }

    fn cut(&self, text: &str) -> Option<String> {
        Some(normalize(shorten(text, self.max_length))).filter(|t| !t.is_empty())
    }

    fn is_blocked(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.blocked_words.iter().any(|word| text.contains(word))
    }
}

/// «Сума в гривнях: 50» не потребує відмінювання числа.
fn money(event: &StreamEvent) -> String {
    let currency = match event.currency.as_deref() {
        Some("UAH") => "сума в гривнях",
        Some("USD") => "сума в доларах",
        Some("EUR") => "сума в євро",
        Some("PLN") => "сума в злотих",
        Some("GBP") => "сума у фунтах",
        _ => return String::new(),
    };
    event.amount.map_or(String::new(), |amount| format!("{currency}: {}", amount / 100))
}

fn split_command(text: &str) -> (bool, &str) {
    match text.split_once(char::is_whitespace) {
        Some((first, rest)) if first.eq_ignore_ascii_case(COMMAND) => (true, rest),
        _ => (false, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sa_core::model::{Author, Platform};

    fn message(text: &str) -> ChatMessage {
        ChatMessage {
            platform: Platform::Twitch,
            id: "m".into(),
            author: Author {
                id: "1".into(),
                login: "olena".into(),
                name: "Олена".into(),
                is_owner: false,
                is_moderator: false,
                is_subscriber: false,
            },
            text: text.into(),
            speech: text.into(),
            reply_to: None,
            received_at: 0,
        }
    }

    fn event(kind: Kind, amount: i64, note: &str) -> StreamEvent {
        StreamEvent {
            platform: Platform::Twitch,
            id: "e".into(),
            kind,
            user_name: Some("Олена".into()),
            amount: Some(amount),
            currency: None,
            message: Some(note.into()),
            received_at: 0,
        }
    }

    #[test]
    fn names_are_optional() {
        let mut settings = Settings::default();
        assert_eq!(settings.message(&message("Привіт!"), None).unwrap(), "олена каже: привіт!");
        settings.read_names = false;
        assert_eq!(settings.message(&message("Привіт!"), None).unwrap(), "привіт!");
    }

    #[test]
    fn own_name_replaces_the_account_name() {
        let settings = Settings { blocked_words: vec!["олена".into()], ..Settings::default() };
        assert_eq!(settings.message(&message("Привіт"), None).unwrap(), "привіт");
        let named = settings.message(&message("Привіт"), Some("Леся")).unwrap();
        assert_eq!(named, "леся каже: привіт");
        let follow = settings.event(&event(Kind::Follow, 0, ""), Some("Леся")).unwrap();
        assert!(follow.starts_with("леся тепер"));
    }

    #[test]
    fn youtube_money_is_phrased() {
        let mut gift = event(Kind::SuperChat, 5000, "Тримай");
        gift.currency = Some("UAH".into());
        let phrase = Settings::default().event(&gift, None).unwrap();
        assert_eq!(phrase, "олена надсилає суперчат. сума в гривнях: п'ятдесят. тримай");
    }

    #[test]
    fn commands_bots_and_blocked_words_are_silent() {
        let settings = Settings {
            ignored_users: vec![" @Nightbot ".into()],
            blocked_words: vec!["СПАМ".into(), " ".into()],
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.message(&message("!uptime"), None), None);
        assert_eq!(settings.message(&message("тут спамлять"), None), None);
        assert_eq!(settings.message(&message("🔥"), None), None);
        let mut bot = message("Привіт");
        bot.author.login = "nightbot".into();
        assert_eq!(settings.message(&bot, None), None);
        assert!(settings.message(&message("Привіт"), None).is_some());
    }

    #[test]
    fn command_mode_reads_only_the_command() {
        let settings = Settings { command_only: true, read_names: false, ..Settings::default() };
        assert_eq!(settings.message(&message("Привіт"), None), None);
        assert_eq!(settings.message(&message("!TTS Привіт"), None).unwrap(), "привіт");
    }

    #[test]
    fn audience_limits_authors() {
        let mut settings = Settings { audience: Audience::Subscribers, ..Settings::default() };
        let mut subscriber = message("Привіт");
        subscriber.author.is_subscriber = true;
        assert!(settings.message(&subscriber, None).is_some());
        assert!(settings.message(&message("Привіт"), None).is_none());
        settings.audience = Audience::Moderators;
        assert!(settings.message(&subscriber, None).is_none());
    }

    #[test]
    fn events_are_phrased() {
        let settings = Settings::default();
        let raid = settings.event(&event(Kind::Raid, 42, ""), None).unwrap();
        assert_eq!(raid, "олена приходить із рейдом. глядачів: сорок два.");
        let resub = settings.event(&event(Kind::Resubscription, 5, "Люблю стріми"), None).unwrap();
        assert!(resub.ends_with("місяців разом: п'ять. люблю стріми"));
        let silent = Settings { read_events: false, ..Settings::default() };
        assert_eq!(silent.event(&event(Kind::Follow, 0, ""), None), None);
    }

    #[test]
    fn broken_numbers_are_repaired() {
        let settings =
            Settings { speed: f32::NAN, volume: 9.0, max_length: 0, ..Settings::default() };
        let fixed = settings.sanitized();
        assert_eq!((fixed.speed, fixed.volume, fixed.max_length), (1.0, 1.0, 20));
    }
}
