//! Вивід звуку через систему (WASAPI у Windows).

use std::num::NonZero;

use rodio::{
    DeviceSinkBuilder, MixerDeviceSink, Player,
    buffer::SamplesBuffer,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
};
use serde::Serialize;

use crate::{Error, Result, engine::SAMPLE_RATE};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

pub fn devices() -> Result<Vec<Device>> {
    let list = cpal::default_host().output_devices().map_err(|e| Error::Audio(e.to_string()))?;
    let mut devices: Vec<_> = list
        .filter_map(|d| {
            Some(Device { id: d.id().ok()?.to_string(), name: d.description().ok()?.to_string() })
        })
        .collect();
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(devices)
}

/// Одна фраза. Звук зупиняється, коли значення знищено.
pub struct Playback {
    player: Player,
    _output: MixerDeviceSink,
}

impl Playback {
    /// Пристрій відкриваємо для кожної фрази, тому зміна типового пристрою діє одразу.
    pub fn start(samples: Vec<f32>, device: Option<&str>, volume: f32) -> Result<Self> {
        let host = cpal::default_host();
        let device = match device {
            None => host.default_output_device(),
            Some(id) => id.parse().ok().and_then(|id| host.device_by_id(&id)),
        }
        .ok_or(Error::NoDevice)?;
        let mut output = DeviceSinkBuilder::from_device(device)
            .and_then(|builder| builder.open_sink_or_fallback())
            .map_err(|e| Error::Audio(e.to_string()))?;
        output.log_on_drop(false);
        let player = Player::connect_new(output.mixer());
        player.set_volume(volume);
        let rate = NonZero::new(SAMPLE_RATE).unwrap_or(NonZero::<u32>::MIN);
        player.append(SamplesBuffer::new(NonZero::<u16>::MIN, rate, samples));
        Ok(Self { player, _output: output })
    }

    pub fn finished(&self) -> bool {
        self.player.empty()
    }

    pub fn update(&self, volume: f32, paused: bool) {
        self.player.set_volume(volume);
        if paused { self.player.pause() } else { self.player.play() }
    }
}
