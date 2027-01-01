//! Озвучування чату: правила відбору, підготовка тексту, локальний синтез і черга.

mod audio;
mod engine;
mod error;
mod numbers;
mod player;
mod rules;
mod text;

pub use audio::{Device, devices};
pub use engine::{Engine, SAMPLE_RATE};
pub use error::{Error, Result};
pub use player::{Status, Tts};
pub use rules::{Audience, Settings, Voice};
pub use text::normalize;
