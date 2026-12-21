//! Converts MUS and MIDI music into one timeline of output frames.

use std::num::NonZeroU32;

use redlink_resources::{
    MidiChannelMessage, MidiEventKind, MidiFormat, MidiFramesPerSecond,
    MidiScore as ResourceMidiScore, MidiTiming, MusEventKind, MusScore,
};

use crate::controller;

/// A channel message scheduled at an output frame.
/// See [`MusicScore::events`] for a caller workflow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScheduledEvent {
    /// Output frame at which the message occurs. See [`MusicScore::events`].
    pub frame: u64,
    /// MIDI channel, with percussion on channel 9. See [`MusicScore::events`].
    pub channel: u8,
    /// MIDI channel message to send to a synthesizer. See [`MusicScore::events`].
    pub message: MidiChannelMessage,
}

/// Failure while converting a music resource into an output timeline.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MusicScoreError {
    /// The requested output sample rate was zero.
    #[error("music output sample rate must be nonzero")]
    ZeroSampleRate,
    /// The MIDI timing header contains a zero clock component or zero tempo.
    #[error("music score contains an invalid timing clock or tempo")]
    InvalidClock,
    /// MIDI type 2 contains separate songs and is not one concurrent timeline.
    #[error("sequential type-2 MIDI files are not supported")]
    UnsupportedFormat,
    /// A frame time cannot be represented by the public `u64` timeline.
    #[error("music score duration exceeds the output frame range")]
    FrameOverflow,
    /// A MUS event contains a channel or controller that cannot be translated.
    #[error("MUS event contains an unsupported channel or controller")]
    UnsupportedMusEvent,
}

/// A converted, sample-rate-specific music timeline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MusicScore {
    sample_rate: NonZeroU32,
    duration_frames: u64,
    events: Vec<ScheduledEvent>,
}

impl MusicScore {
    /// Converts a MUS score at its 140-tick-per-second rate.
    ///
    /// Delays occur after their event. Note velocity starts at 127 per channel
    /// and carries forward when a press omits velocity. Score-end is omitted,
    /// but its delay contributes to duration.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero sample rate, unsupported event, or overflow.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_audio::MusicScore;
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let name = LumpName::parse("D_E1M1")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let mus = store.decode_mus_score(id)?;
    ///     let timeline = MusicScore::from_mus(&mus, 48_000)?;
    ///     println!("{} events", timeline.events().len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_mus(
        score: &MusScore,
        sample_rate: u32,
    ) -> Result<Self, MusicScoreError> {
        let sample_rate = NonZeroU32::new(sample_rate)
            .ok_or(MusicScoreError::ZeroSampleRate)?;
        let mut events = Vec::new();
        let mut velocities = [127u8; 16];
        let mut frame = 0u128;
        let mut remainder = 0u128;
        for event in score.events() {
            let channel = mus_channel(event.channel)?;
            let message = match event.kind {
                MusEventKind::ReleaseKey { note } => {
                    Some(MidiChannelMessage::NoteOff { key: note, velocity: 0 })
                }
                MusEventKind::PressKey { note, velocity } => {
                    let previous = velocities
                        .get_mut(usize::from(event.channel))
                        .ok_or(MusicScoreError::UnsupportedMusEvent)?;
                    if let Some(velocity) = velocity {
                        *previous = velocity;
                    }
                    Some(MidiChannelMessage::NoteOn {
                        key: note,
                        velocity: *previous,
                    })
                }
                MusEventKind::PitchWheel { value } => {
                    Some(MidiChannelMessage::PitchBend {
                        value: u16::from(value) << 6,
                    })
                }
                MusEventKind::SystemEvent { controller } => {
                    Some(MidiChannelMessage::Controller {
                        controller: system_controller(controller)?,
                        value: 0,
                    })
                }
                MusEventKind::ChangeController { controller: 0, value } => {
                    Some(MidiChannelMessage::ProgramChange { program: value })
                }
                MusEventKind::ChangeController { controller, value } => {
                    Some(MidiChannelMessage::Controller {
                        controller: change_controller(controller)?,
                        value,
                    })
                }
                MusEventKind::ScoreEnd => None,
            };
            if let Some(message) = message {
                events.push(ScheduledEvent {
                    frame: u64::try_from(frame)
                        .map_err(|_| MusicScoreError::FrameOverflow)?,
                    channel,
                    message,
                });
            }
            let numerator = u128::from(event.delay)
                * u128::from(sample_rate.get())
                + remainder;
            frame += numerator / 140;
            remainder = numerator % 140;
        }
        Ok(Self {
            sample_rate,
            duration_frames: u64::try_from(frame)
                .map_err(|_| MusicScoreError::FrameOverflow)?,
            events,
        })
    }

    /// Converts a type-0 or type-1 MIDI file into output-frame events.
    ///
    /// Parallel tracks merge by absolute tick, then track index and event
    /// order. Metrical files use tempo events (500,000 µs per beat by default);
    /// SMPTE files use their declared frame clock. Metadata, tempo, and track
    /// end markers affect timing but are not emitted as channel messages.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero sample rate or clock, type-2 MIDI, or overflow.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_audio::MusicScore;
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("freedoom2.wad")?;
    /// let name = LumpName::parse("D_RUNNIN")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let midi = store.decode_midi_score(id)?;
    ///     let timeline = MusicScore::from_midi(&midi, 48_000)?;
    ///     println!("{} events", timeline.events().len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_midi(
        score: &ResourceMidiScore,
        sample_rate: u32,
    ) -> Result<Self, MusicScoreError> {
        let sample_rate = NonZeroU32::new(sample_rate)
            .ok_or(MusicScoreError::ZeroSampleRate)?;
        if score.format() == MidiFormat::Sequential {
            return Err(MusicScoreError::UnsupportedFormat);
        }
        validate_timing(score.timing())?;
        let mut ordered = Vec::new();
        for (track_index, track) in score.tracks().iter().enumerate() {
            let mut tick = 0u64;
            for (event_index, event) in track.iter().enumerate() {
                tick = tick
                    .checked_add(u64::from(event.delta_ticks))
                    .ok_or(MusicScoreError::FrameOverflow)?;
                ordered.push(AbsoluteEvent {
                    tick,
                    track_index,
                    event_index,
                    event,
                });
            }
        }
        ordered.sort_by_key(|event| {
            (event.tick, event.track_index, event.event_index)
        });

        let mut events = Vec::new();
        let mut tick = 0u64;
        let mut frames = 0u128;
        let mut remainder = 0u128;
        let mut tempo = 500_000u32;
        for item in ordered {
            let (increment, next_remainder) = frame_increment(
                item.tick - tick,
                sample_rate.get(),
                score.timing(),
                tempo,
                remainder,
            )?;
            frames = frames
                .checked_add(increment)
                .ok_or(MusicScoreError::FrameOverflow)?;
            remainder = next_remainder;
            tick = item.tick;
            match &item.event.kind {
                MidiEventKind::Tempo { microseconds_per_beat } => {
                    if *microseconds_per_beat == 0 {
                        return Err(MusicScoreError::InvalidClock);
                    }
                    tempo = *microseconds_per_beat;
                }
                MidiEventKind::Channel { channel, message } => {
                    events.push(ScheduledEvent {
                        frame: u64::try_from(frames)
                            .map_err(|_| MusicScoreError::FrameOverflow)?,
                        channel: *channel,
                        message: *message,
                    })
                }
                MidiEventKind::EndOfTrack
                | MidiEventKind::SystemExclusive { .. }
                | MidiEventKind::Meta { .. } => {}
            }
        }
        Ok(Self {
            sample_rate,
            duration_frames: u64::try_from(frames)
                .map_err(|_| MusicScoreError::FrameOverflow)?,
            events,
        })
    }

    /// Returns the nonzero output rate in hertz.
    /// See [`MusicScore::from_mus`] and [`MusicScore::from_midi`] for examples.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate.get()
    }

    pub(crate) const fn nonzero_sample_rate(&self) -> NonZeroU32 {
        self.sample_rate
    }

    /// Returns the total score duration in output frames.
    /// See [`MusicScore::from_mus`] and [`MusicScore::from_midi`] for examples.
    #[must_use]
    pub const fn duration_frames(&self) -> u64 {
        self.duration_frames
    }

    /// Returns channel events in playback order.
    /// See [`MusicScore::from_mus`] and [`MusicScore::from_midi`] for examples.
    #[must_use]
    pub fn events(&self) -> &[ScheduledEvent] {
        &self.events
    }
}

struct AbsoluteEvent<'a> {
    tick: u64,
    track_index: usize,
    event_index: usize,
    event: &'a redlink_resources::MidiEvent,
}

fn validate_timing(timing: MidiTiming) -> Result<(), MusicScoreError> {
    match timing {
        MidiTiming::Metrical { ticks_per_beat: 0 }
        | MidiTiming::Timecode { ticks_per_frame: 0, .. } => {
            Err(MusicScoreError::InvalidClock)
        }
        _ => Ok(()),
    }
}

fn mus_channel(channel: u8) -> Result<u8, MusicScoreError> {
    match channel {
        0..=8 => Ok(channel),
        15 => Ok(9),
        9..=14 => {
            channel.checked_add(1).ok_or(MusicScoreError::UnsupportedMusEvent)
        }
        _ => Err(MusicScoreError::UnsupportedMusEvent),
    }
}

/// The MIDI controller for a MUS system event, which carries no value.
fn system_controller(controller: u8) -> Result<u8, MusicScoreError> {
    match controller {
        10 => Ok(controller::ALL_SOUND_OFF),
        11 => Ok(controller::ALL_NOTES_OFF),
        12 => Ok(controller::MONO_MODE),
        13 => Ok(controller::POLY_MODE),
        14 => Ok(controller::RESET_ALL_CONTROLLERS),
        _ => Err(MusicScoreError::UnsupportedMusEvent),
    }
}

/// The MIDI controller for a MUS controller change. MUS controller 0, the
/// instrument, becomes a program change before this.
fn change_controller(controller: u8) -> Result<u8, MusicScoreError> {
    match controller {
        1 => Ok(controller::BANK_SELECT_LSB),
        2 => Ok(controller::MODULATION),
        3 => Ok(controller::VOLUME),
        4 => Ok(controller::PAN),
        5 => Ok(controller::EXPRESSION),
        6 => Ok(controller::REVERB_DEPTH),
        7 => Ok(controller::CHORUS_DEPTH),
        8 => Ok(controller::SUSTAIN),
        9 => Ok(controller::SOFT_PEDAL),
        _ => Err(MusicScoreError::UnsupportedMusEvent),
    }
}

fn frame_increment(
    ticks: u64,
    sample_rate: u32,
    timing: MidiTiming,
    tempo: u32,
    remainder: u128,
) -> Result<(u128, u128), MusicScoreError> {
    let (factor, denominator) = match timing {
        MidiTiming::Metrical { ticks_per_beat } => (
            u128::from(tempo) * u128::from(sample_rate),
            u128::from(ticks_per_beat) * 1_000_000,
        ),
        MidiTiming::Timecode { frames_per_second, ticks_per_frame } => {
            let (fps_num, fps_den) = match frames_per_second {
                MidiFramesPerSecond::Fps24 => (24u128, 1u128),
                MidiFramesPerSecond::Fps25 => (25, 1),
                MidiFramesPerSecond::Fps29_97 => (30_000, 1_001),
                MidiFramesPerSecond::Fps30 => (30, 1),
            };
            (
                u128::from(sample_rate) * fps_den,
                fps_num * u128::from(ticks_per_frame),
            )
        }
    };
    let numerator = u128::from(ticks)
        .checked_mul(factor)
        .and_then(|value| value.checked_add(remainder))
        .ok_or(MusicScoreError::FrameOverflow)?;
    Ok((numerator / denominator, numerator % denominator))
}

#[cfg(test)]
mod tests;
