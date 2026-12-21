//! Bounded, device-independent audio mixing for decoded Redlink resources.
//!
//! The mixer accepts owned shared [`DmxSound`] resources and writes interleaved
//! stereo floating-point frames into caller-provided buffers. Device setup and
//! gameplay sound selection remain with callers.
//!
//! ```
//! use std::num::{NonZeroU32, NonZeroUsize};
//! use redlink_audio::Mixer;
//! let mixer = Mixer::new(NonZeroU32::new(48_000).unwrap_or(NonZeroU32::MIN), NonZeroUsize::new(32).unwrap_or(NonZeroUsize::MIN));
//! assert_eq!(mixer.output_sample_rate(), 48_000);
//! ```

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

pub use redlink_resources::DmxSound;

/// Identifies one playback channel within a [`Mixer`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ChannelId(u64);

/// Caller-owned identity for sounds that replace or update together.
///
/// IDs are scoped by the caller; the mixer only compares their numeric value.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SoundOrigin(u64);

impl SoundOrigin {
    /// Creates an origin ID in the caller's namespace.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the caller-supplied value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Failure when adding a sound to a mixer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PlayError {
    /// Either channel gain is non-finite or outside the inclusive `0..=1` range.
    #[error("channel gain must be finite and in 0..=1")]
    InvalidGain,
    /// Playback ratio is non-finite or outside `0.25..=4.0`.
    #[error("playback ratio must be finite and in 0.25..=4.0")]
    InvalidPitch,
    /// Every configured channel slot is occupied.
    #[error("all mixer channels are occupied")]
    CapacityReached,
    /// The mixer exhausted its monotonically increasing channel identifiers.
    #[error("mixer channel identifiers are exhausted")]
    ChannelIdsExhausted,
}

#[derive(Debug)]
struct Voice {
    id: ChannelId,
    sound: Arc<DmxSound>,
    position: f64,
    gain: [f32; 2],
    pitch: f64,
    origin: Option<SoundOrigin>,
    priority: u16,
}

/// A bounded stereo PCM mixer with a fixed set of playback slots.
#[derive(Debug)]
pub struct Mixer {
    output_rate: NonZeroU32,
    slots: Vec<Option<Voice>>,
    next_id: u64,
}

impl Mixer {
    /// Creates a mixer with a nonzero output rate and fixed channel capacity.
    ///
    /// The slot table is allocated once here. Rendering reuses it and performs
    /// no allocations. At most `max_channels` sounds can play simultaneously.
    #[must_use]
    pub fn new(output_rate: NonZeroU32, max_channels: NonZeroUsize) -> Self {
        Self {
            output_rate,
            slots: (0..max_channels.get()).map(|_| None).collect(),
            next_id: 0,
        }
    }

    /// Returns the output sample rate in hertz.
    #[must_use]
    pub const fn output_sample_rate(&self) -> u32 {
        self.output_rate.get()
    }

    /// Starts a sound with independent left and right linear gains.
    ///
    /// Gains must be finite and in `0..=1`. A sound is shared without copying its sample
    /// buffer. The returned ID remains valid until stopped or the sound ends.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::InvalidGain`] for non-finite gains or gains outside `0..=1`,
    /// [`PlayError::CapacityReached`] when all slots are occupied, or
    /// [`PlayError::ChannelIdsExhausted`] after the ID space is consumed.
    pub fn play(
        &mut self,
        sound: Arc<DmxSound>,
        gain: [f32; 2],
    ) -> Result<ChannelId, PlayError> {
        self.start(sound, gain, None, 64, false)
    }

    /// Starts a sound associated with a caller-owned origin and priority.
    ///
    /// An origin can own at most one active sound; a new sound from the same
    /// origin replaces its previous sound. Lower priority numbers are more
    /// important. When full, this can replace the oldest channel among those
    /// with the worst numeric priority that is no more important than the new
    /// sound. If no channel is eligible, all active sounds remain untouched.
    pub fn play_from(
        &mut self,
        sound: Arc<DmxSound>,
        gain: [f32; 2],
        origin: SoundOrigin,
        priority: u16,
    ) -> Result<ChannelId, PlayError> {
        self.start(sound, gain, Some(origin), priority, true)
    }

    fn start(
        &mut self,
        sound: Arc<DmxSound>,
        gain: [f32; 2],
        origin: Option<SoundOrigin>,
        priority: u16,
        allow_steal: bool,
    ) -> Result<ChannelId, PlayError> {
        if !gain
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        {
            return Err(PlayError::InvalidGain);
        }
        let next = self
            .next_id
            .checked_add(1)
            .ok_or(PlayError::ChannelIdsExhausted)?;
        let index = origin
            .and_then(|origin| {
                self.slots.iter().position(|slot| {
                    slot.as_ref()
                        .is_some_and(|voice| voice.origin == Some(origin))
                })
            })
            .or_else(|| self.slots.iter().position(Option::is_none))
            .or_else(|| {
                allow_steal.then(|| self.steal_candidate(priority)).flatten()
            })
            .ok_or(PlayError::CapacityReached)?;
        let Some(slot) = self.slots.get_mut(index) else {
            return Err(PlayError::CapacityReached);
        };
        let id = ChannelId(self.next_id);
        self.next_id = next;
        *slot = Some(Voice {
            id,
            sound,
            position: 0.0,
            gain,
            pitch: 1.0,
            origin,
            priority,
        });
        Ok(id)
    }

    fn steal_candidate(&self, incoming_priority: u16) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                slot.as_ref().map(|voice| (index, voice))
            })
            .filter(|(_, voice)| voice.priority >= incoming_priority)
            .max_by(|(_, a), (_, b)| {
                a.priority.cmp(&b.priority).then_with(|| b.id.0.cmp(&a.id.0))
            })
            .map(|(index, _)| index)
    }

    /// Changes the stereo gain of an active channel.
    ///
    /// Each gain must be finite and in `0..=1`. Returns `Ok(false)` when the
    /// channel is no longer active.
    pub fn set_gain(
        &mut self,
        id: ChannelId,
        gain: [f32; 2],
    ) -> Result<bool, PlayError> {
        if !gain
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        {
            return Err(PlayError::InvalidGain);
        }
        let Some(voice) = self.active_voice_mut(id) else { return Ok(false) };
        voice.gain = gain;
        Ok(true)
    }

    /// Changes the playback-rate ratio of an active channel.
    ///
    /// `1.0` preserves the source rate. Values from `0.25` through `4.0` are
    /// supported. Returns `Ok(false)` when the channel is no longer active.
    pub fn set_pitch(
        &mut self,
        id: ChannelId,
        ratio: f64,
    ) -> Result<bool, PlayError> {
        if !ratio.is_finite() || !(0.25..=4.0).contains(&ratio) {
            return Err(PlayError::InvalidPitch);
        }
        let Some(voice) = self.active_voice_mut(id) else { return Ok(false) };
        voice.pitch = ratio;
        Ok(true)
    }

    /// Stops the sound associated with an origin, if it is active.
    pub fn stop_origin(&mut self, origin: SoundOrigin) -> bool {
        if let Some(slot) = self.slots.iter_mut().find(|slot| {
            slot.as_ref().is_some_and(|voice| voice.origin == Some(origin))
        }) {
            *slot = None;
            true
        } else {
            false
        }
    }

    /// Changes an active origin's stereo gain. Returns false if it has no sound.
    pub fn set_origin_gain(
        &mut self,
        origin: SoundOrigin,
        gain: [f32; 2],
    ) -> Result<bool, PlayError> {
        if !gain
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        {
            return Err(PlayError::InvalidGain);
        }
        let Some(voice) = self
            .slots
            .iter_mut()
            .filter_map(Option::as_mut)
            .find(|voice| voice.origin == Some(origin))
        else {
            return Ok(false);
        };
        voice.gain = gain;
        Ok(true)
    }

    /// Changes an active origin's playback-rate ratio. Returns false if inactive.
    pub fn set_origin_pitch(
        &mut self,
        origin: SoundOrigin,
        ratio: f64,
    ) -> Result<bool, PlayError> {
        if !ratio.is_finite() || !(0.25..=4.0).contains(&ratio) {
            return Err(PlayError::InvalidPitch);
        }
        let Some(voice) = self
            .slots
            .iter_mut()
            .filter_map(Option::as_mut)
            .find(|voice| voice.origin == Some(origin))
        else {
            return Ok(false);
        };
        voice.pitch = ratio;
        Ok(true)
    }

    fn active_voice_mut(&mut self, id: ChannelId) -> Option<&mut Voice> {
        self.slots
            .iter_mut()
            .filter_map(Option::as_mut)
            .find(|voice| voice.id == id)
    }

    /// Stops one channel, returning whether that ID was active.
    pub fn stop(&mut self, id: ChannelId) -> bool {
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|voice| voice.id == id))
        {
            *slot = None;
            true
        } else {
            false
        }
    }

    /// Stops every active sound.
    pub fn stop_all(&mut self) {
        self.slots.iter_mut().for_each(|slot| *slot = None);
    }

    /// Clears and fills the caller's stereo output frames.
    ///
    /// Samples are interpreted as unsigned 8-bit PCM centered at 128,
    /// linearly resampled to the configured output rate, mixed with each
    /// channel's stereo gain, then clamped to `[-1.0, 1.0]`. Ended voices are
    /// removed. This operation does not allocate.
    pub fn render(&mut self, output: &mut [[f32; 2]]) {
        output.fill([0.0; 2]);
        for frame in output {
            let mut mixed = [0.0f32; 2];
            for slot in &mut self.slots {
                let Some(voice) = slot.as_mut() else { continue };
                let samples = voice.sound.samples();
                if samples.is_empty() || voice.position >= samples.len() as f64
                {
                    *slot = None;
                    continue;
                }
                let base = voice.position.floor() as usize;
                let fraction = (voice.position - base as f64) as f32;
                let Some(&first) = samples.get(base) else {
                    *slot = None;
                    continue;
                };
                let second = samples
                    .get(base.saturating_add(1))
                    .copied()
                    .unwrap_or(first);
                let a = (f32::from(first) - 128.0) / 128.0;
                let b = (f32::from(second) - 128.0) / 128.0;
                let sample = a + (b - a) * fraction;
                for (mix, gain) in mixed.iter_mut().zip(voice.gain) {
                    *mix += sample * gain;
                }
                voice.position += f64::from(voice.sound.sample_rate())
                    * voice.pitch
                    / f64::from(self.output_rate.get());
                if voice.position >= samples.len() as f64 {
                    *slot = None;
                }
            }
            for (target, value) in frame.iter_mut().zip(mixed) {
                *target = value.clamp(-1.0, 1.0);
            }
        }
    }
}

mod controller;
mod spatial;
pub use spatial::spatial_gains;

mod output;
pub use output::{AudioOutput, OutputError};

mod score;
pub use score::{MusicScore, MusicScoreError, ScheduledEvent};

mod opl;
pub use opl::OplSynth;

mod player;
pub use player::MusicPlayer;

#[cfg(test)]
mod tests;
