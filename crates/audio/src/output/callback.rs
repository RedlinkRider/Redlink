//! What runs on the audio thread: applying queued commands and filling the
//! device's buffer. Nothing here may free memory or block, so players no
//! longer needed go back to the output's owner.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::traits::DeviceTrait;
use cpal::{FromSample, SizedSample};
use rtrb::{Consumer, Producer, PushError};

use super::{COMMAND_CAPACITY, OutputError};
use crate::{DmxSound, Mixer, MusicPlayer, SoundOrigin};

pub(super) enum Command {
    Play {
        sound: Arc<DmxSound>,
        gain: [f32; 2],
        origin: SoundOrigin,
        priority: u16,
        pitch: f64,
    },
    SetGain {
        origin: SoundOrigin,
        gain: [f32; 2],
    },
    SetPitch {
        origin: SoundOrigin,
        ratio: f64,
    },
    Stop(SoundOrigin),
    StopAll,
    MasterGain(f32),
    StartMusic(Box<MusicPlayer>),
    StopMusic,
    MusicGain(f32),
    EffectsGain(f32),
}

struct Runtime {
    mixer: Mixer,
    commands: Consumer<Command>,
    retired: Producer<Box<MusicPlayer>>,
    channels: usize,
    master_gain: f32,
    effects_gain: f32,
    music_gain: f32,
    music: Option<Box<MusicPlayer>>,
    pending_retirement: Option<Box<MusicPlayer>>,
}

impl Runtime {
    fn new(
        sample_rate: std::num::NonZeroU32,
        channels: u16,
        max_channels: NonZeroUsize,
        commands: Consumer<Command>,
        retired: Producer<Box<MusicPlayer>>,
    ) -> Self {
        Self {
            mixer: Mixer::new(sample_rate, max_channels),
            commands,
            retired,
            channels: usize::from(channels).max(1),
            master_gain: 1.0,
            effects_gain: 1.0,
            music_gain: 1.0,
            music: None,
            pending_retirement: None,
        }
    }

    fn apply_commands(&mut self) {
        self.flush_retirement();
        for _ in 0..COMMAND_CAPACITY {
            let replaces_music = matches!(
                self.commands.peek(),
                Ok(Command::StartMusic(_) | Command::StopMusic)
            );
            // Dropping a player frees memory, which the audio callback must
            // not do. The command waits until the old player can be retired.
            if replaces_music
                && self.music.is_some()
                && (self.pending_retirement.is_some()
                    || self.retired.slots() == 0)
            {
                break;
            }
            let Ok(command) = self.commands.pop() else { break };
            match command {
                Command::Play { sound, gain, origin, priority, pitch } => {
                    if let Ok(id) =
                        self.mixer.play_from(sound, gain, origin, priority)
                    {
                        let _ = self.mixer.set_pitch(id, pitch);
                    }
                }
                Command::SetGain { origin, gain } => {
                    let _ = self.mixer.set_origin_gain(origin, gain);
                }
                Command::SetPitch { origin, ratio } => {
                    let _ = self.mixer.set_origin_pitch(origin, ratio);
                }
                Command::Stop(origin) => {
                    self.mixer.stop_origin(origin);
                }
                Command::StopAll => self.mixer.stop_all(),
                Command::MasterGain(gain) => self.master_gain = gain,
                Command::StartMusic(player) => self.replace_music(Some(player)),
                Command::StopMusic => self.replace_music(None),
                Command::MusicGain(gain) => self.music_gain = gain,
                Command::EffectsGain(gain) => self.effects_gain = gain,
            }
        }
    }

    fn replace_music(&mut self, player: Option<Box<MusicPlayer>>) {
        if let Some(old) = std::mem::replace(&mut self.music, player)
            && let Err(PushError::Full(old)) = self.retired.push(old)
        {
            self.pending_retirement = Some(old);
        }
    }

    fn flush_retirement(&mut self) {
        let Some(old) = self.pending_retirement.take() else { return };
        if let Err(PushError::Full(old)) = self.retired.push(old) {
            self.pending_retirement = Some(old);
        }
    }

    fn render<T>(&mut self, data: &mut [T])
    where
        T: SizedSample + FromSample<f32>,
    {
        self.apply_commands();
        let mut effects = [[0.0f32; 2]];
        let mut music = [[0.0f32; 2]];
        for output_frame in data.chunks_exact_mut(self.channels) {
            self.mixer.render(&mut effects);
            if let Some(player) = self.music.as_mut() {
                player.render(&mut music);
            } else {
                music = [[0.0; 2]];
            }
            let [[effect_left, effect_right]] = effects;
            let [[music_left, music_right]] = music;
            let left = ((effect_left * self.effects_gain
                + music_left * self.music_gain)
                * self.master_gain)
                .clamp(-1.0, 1.0);
            let right = ((effect_right * self.effects_gain
                + music_right * self.music_gain)
                * self.master_gain)
                .clamp(-1.0, 1.0);
            let mut outputs = output_frame.iter_mut();
            if self.channels == 1 {
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample((left + right) * 0.5);
                }
            } else {
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample(left);
                }
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample(right);
                }
                for sample in outputs {
                    *sample = T::from_sample(0.0);
                }
            }
        }
        for sample in data.chunks_exact_mut(self.channels).into_remainder() {
            *sample = T::EQUILIBRIUM;
        }
    }
}

pub(super) fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    consumer: Consumer<Command>,
    retired: Producer<Box<MusicPlayer>>,
    max_channels: NonZeroUsize,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<f32>,
{
    let rate = config.sample_rate;
    let channels = config.channels;
    let rate = std::num::NonZeroU32::new(rate).ok_or(
        OutputError::InvalidConfiguration("device reported a zero sample rate"),
    )?;
    let mut runtime =
        Runtime::new(rate, channels, max_channels, consumer, retired);
    let stream = device
        .build_output_stream::<T, _, _>(
            config,
            move |data, _| runtime.render(data),
            move |error: cpal::Error| {
                if ends_stream(error.kind()) {
                    failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(OutputError::BuildStream)?;
    Ok(stream)
}

/// Whether a stream error stops the stream: the device or its host is gone,
/// or the stream must be rebuilt. The backend keeps the stream running after
/// any other error, such as an underrun or the transient ALSA I/O error that
/// PipeWire's ALSA plugin can report just after a stream starts.
const fn ends_stream(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::DeviceNotAvailable
            | cpal::ErrorKind::HostUnavailable
            | cpal::ErrorKind::StreamInvalidated
    )
}

#[cfg(test)]
mod tests;
