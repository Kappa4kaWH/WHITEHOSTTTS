#![allow(clippy::unwrap_used)]

//! Справжній синтез. Потрібні файли з `npm run assets`.

use std::{path::PathBuf, sync::Arc, time::Duration};

use sa_core::{
    bus::AppEvent,
    model::{Author, ChatMessage, ChatRemoval, Platform, Removed},
};
use sa_tts::{Engine, Error, SAMPLE_RATE, Settings, Status, Tts, Voice, normalize};

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
}

#[test]
fn every_voice_speaks_and_speed_matters() {
    let mut engine = Engine::load(&assets()).unwrap();
    let text = normalize("Дякуємо Олені за підтримку! Вона подарувала 5 підписок на канал.");
    let mut seconds = |voice, speed| {
        let samples = engine.synthesize(&text, voice, speed).unwrap();
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let energy = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        assert!(energy > 0.001, "silence");
        samples.len() as f32 / SAMPLE_RATE as f32
    };
    for voice in [Voice::Lada, Voice::Mykyta, Voice::Tetiana] {
        let normal = seconds(voice, 1.0);
        assert!((2.0..9.0).contains(&normal), "{voice:?} {normal}");
        assert!(seconds(voice, 1.6) < normal * 0.8);
    }
    assert_eq!(engine.synthesize("", Voice::Lada, 1.0), Err(Error::Empty));
}

fn chat(id: &str, user: &str) -> AppEvent {
    let author = Author {
        id: user.into(),
        login: user.into(),
        name: user.into(),
        is_owner: false,
        is_moderator: false,
        is_subscriber: false,
    };
    AppEvent::Chat(Arc::new(ChatMessage {
        platform: Platform::Twitch,
        id: id.into(),
        author,
        text: "привіт".into(),
        speech: "привіт".into(),
        reply_to: None,
        received_at: 0,
    }))
}

#[test]
fn queue_follows_moderation_and_switches() {
    let tts = Tts::start(assets(), Settings::default()).unwrap();
    let status = tts.status();
    let queued = || status.borrow().queued;
    tts.set_paused(true);
    for (id, user) in [("1", "a"), ("2", "b"), ("3", "a"), ("4", "c")] {
        tts.handle(&chat(id, user), None);
    }
    assert_eq!(queued(), 4);
    for (removed, left) in [(Removed::User("a".into()), 2), (Removed::Message("2".into()), 1)] {
        tts.handle(
            &AppEvent::Removal(Arc::new(ChatRemoval { platform: Platform::Twitch, removed })),
            None,
        );
        assert_eq!(queued(), left);
    }
    (0..100).for_each(|i| tts.handle(&chat(&i.to_string(), "d"), None));
    assert_eq!(queued(), 30);
    tts.configure(Settings { enabled: false, ..Settings::default() });
    assert_eq!(queued(), 0);
    tts.handle(&chat("5", "a"), None);
    assert_eq!(queued(), 0);
}

#[tokio::test]
async fn missing_device_is_reported() {
    let settings = Settings { device: Some("alsa:немає".into()), ..Settings::default() };
    let tts = Tts::start(assets(), settings).unwrap();
    let mut status = tts.status();
    tts.test("Перевірка").unwrap();
    assert_eq!(tts.test("🔥"), Err(Error::Empty));
    let failed = |s: &Status| s.error.is_some() && s.current.is_none();
    let wait = tokio::time::timeout(Duration::from_secs(20), status.wait_for(failed));
    assert_eq!(wait.await.unwrap().unwrap().error, Some(Error::NoDevice));
}
