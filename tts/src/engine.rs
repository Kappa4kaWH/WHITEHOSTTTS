//! Локальний синтез: модель Piper (CC0) через ONNX Runtime.

use std::{path::Path, sync::OnceLock};

use ort::{environment::Environment, ep, session::Session, value::Tensor};
use unicode_normalization::UnicodeNormalization;

use crate::{Error, Result, rules::Voice};

pub const SAMPLE_RATE: u32 = 22_050;
/// Позиція символу дорівнює його номеру в моделі.
const SYMBOLS: &str = "_^$ !',-.:;?абвгґдеєжзиіїйклмнопрстуфхцчшщьюя\u{301}\u{306}\u{308}—";
const PAD: i64 = 0;
const START: i64 = 1;
const END: i64 = 2;
const NOISE: f32 = 0.667;
const NOISE_WIDTH: f32 = 0.8;
const PEAK: f32 = 0.9;
#[cfg(windows)]
const RUNTIME: &str = "onnxruntime.dll";
#[cfg(not(windows))]
const RUNTIME: &str = "libonnxruntime.so";

pub struct Engine(Session);

impl Engine {
    /// `assets` містить voice.onnx і бібліотеку ONNX Runtime.
    pub fn load(assets: &Path) -> Result<Self> {
        static STARTED: OnceLock<Result<Environment>> = OnceLock::new();
        let env = STARTED
            .get_or_init(|| {
                // Повний шлях: у System32 може лежати старіша версія.
                let env = ort::init_from(assets.join(RUNTIME)).map_err(failed)?;
                env.with_name("whitehost-tts").with_telemetry(false).build().map_err(failed)
            })
            .as_ref()
            .map_err(Error::clone)?;
        let open = || -> ort::Result<Session> {
            Session::builder(env)?
                .with_intra_threads(2)?
                // Без запасу пам'яті між фразами: процес менший, швидкість майже та сама.
                .with_memory_pattern(false)?
                .with_execution_providers([ep::CPU::default().with_arena_allocator(false).build()])?
                .commit_from_file(assets.join("voice.onnx"))
        };
        open().map(Self).map_err(failed)
    }

    /// Текст має пройти `normalize`. Повертає моно 22 050 Гц.
    pub fn synthesize(&mut self, text: &str, voice: Voice, speed: f32) -> Result<Vec<f32>> {
        let ids = encode(text);
        if ids.len() <= 3 {
            return Err(Error::Empty);
        }
        let length = ids.len() as i64;
        let run = || -> ort::Result<Vec<f32>> {
            let outputs = self.0.run(ort::inputs! {
                "input" => Tensor::from_array(([1, length], ids))?,
                "input_lengths" => Tensor::from_array(([1], vec![length]))?,
                "scales" => Tensor::from_array(([3], vec![NOISE, 1.0 / speed, NOISE_WIDTH]))?,
                "sid" => Tensor::from_array(([1], vec![voice as i64]))?,
            })?;
            Ok(outputs[0].try_extract_tensor::<f32>()?.1.to_vec())
        };
        let mut samples = run().map_err(|e| Error::Synthesis(e.to_string()))?;
        let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
        if peak > 0.01 {
            samples.iter_mut().for_each(|s| *s *= PEAK / peak);
        }
        Ok(samples)
    }
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Engine(error.to_string())
}

/// Модель навчено на розкладеному Unicode, де «й» — це «и» з окремим знаком.
fn encode(text: &str) -> Vec<i64> {
    let mut ids = vec![START, PAD];
    for c in text.nfd() {
        if let Some(id) = SYMBOLS.chars().position(|s| s == c) {
            ids.extend([id as i64, PAD]);
        }
    }
    ids.push(END);
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_match_the_model() {
        assert_eq!(encode("а я"), [1, 0, 12, 0, 3, 0, 44, 0, 2]);
        assert_eq!(encode("й"), [1, 0, 22, 0, 46, 0, 2]);
        assert_eq!(encode("ї"), [1, 0, 23, 0, 47, 0, 2]);
        assert_eq!(encode("ґ"), [1, 0, 16, 0, 2]);
    }
}
