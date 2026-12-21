//! Decodes MUS scores and DMX sound effects.

use crate::{ResourceError, ResourceId, ResourceStore};

/// A decoded MUS event kind, with all format fields preserved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MusEventKind {
    /// Releases the specified key. See [`ResourceStore::decode_mus_score`].
    ReleaseKey {
        /// Note number, from 0 through 127.
        note: u8,
    },
    /// Presses a key, optionally supplying its velocity. See [`ResourceStore::decode_mus_score`].
    PressKey {
        /// Note number, from 0 through 127.
        note: u8,
        /// Velocity when the event supplies one.
        velocity: Option<u8>,
    },
    /// Changes the pitch wheel by the raw MUS value. See [`ResourceStore::decode_mus_score`].
    PitchWheel {
        /// Raw pitch wheel value.
        value: u8,
    },
    /// Sends a MUS system controller event. See [`ResourceStore::decode_mus_score`].
    SystemEvent {
        /// Controller number.
        controller: u8,
    },
    /// Changes a controller or instrument patch. See [`ResourceStore::decode_mus_score`].
    ChangeController {
        /// Controller number; zero denotes patch selection.
        controller: u8,
        /// Controller value or patch number.
        value: u8,
    },
    /// Terminates the score. See [`ResourceStore::decode_mus_score`].
    ScoreEnd,
}

/// One decoded MUS event and its timing information.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MusEvent {
    /// MUS channel, from 0 through 15. See [`ResourceStore::decode_mus_score`].
    pub channel: u8,
    /// The decoded event payload. See [`ResourceStore::decode_mus_score`].
    pub kind: MusEventKind,
    /// Delay after this event in MUS ticks. See [`ResourceStore::decode_mus_score`].
    pub delay: u32,
}

/// An owned decoded MUS score, independent of the source store.
/// See [`ResourceStore::decode_mus_score`] for a caller example.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MusScore {
    score_length: u16,
    score_start: u16,
    primary_channels: u16,
    secondary_channels: u16,
    reserved: u16,
    instruments: Vec<u16>,
    events: Vec<MusEvent>,
}

impl MusScore {
    fn decode(bytes: &[u8]) -> Result<Self, MusScoreError> {
        let score = crustywad::audio::MusScore::parse(
            bytes,
            &crustywad::ParseOptions::strict(),
        )
        .map_err(MusScoreError::Parse)?;
        if bytes.len() < 16 {
            return Err(MusScoreError::TruncatedInstrumentHeader(bytes.len()));
        }
        let instrument_count = usize::from(u16::from_le_bytes(
            bytes
                .get(12..14)
                .and_then(|field| <[u8; 2]>::try_from(field).ok())
                .ok_or(MusScoreError::TruncatedInstrumentHeader(bytes.len()))?,
        ));
        let reserved = u16::from_le_bytes(
            bytes
                .get(14..16)
                .and_then(|field| <[u8; 2]>::try_from(field).ok())
                .ok_or(MusScoreError::TruncatedInstrumentHeader(bytes.len()))?,
        );
        let instrument_end = 16usize + instrument_count * 2;
        // crustywad currently projects the instrument list two bytes early;
        // remove this adapter once the parser reads past the reserved word.
        let instruments = if instrument_end <= usize::from(score.score_start())
            && instrument_end <= bytes.len()
        {
            bytes
                .get(16..instrument_end)
                .ok_or(MusScoreError::TruncatedInstrumentHeader(bytes.len()))?
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            score_length: score.score_length(),
            score_start: score.score_start(),
            primary_channels: score.primary_channels(),
            secondary_channels: score.secondary_channels(),
            reserved,
            instruments,
            events: score
                .events()
                .iter()
                .map(|event| MusEvent {
                    channel: event.channel,
                    kind: match event.kind {
                        crustywad::audio::MusEventKind::ReleaseKey { note } => {
                            MusEventKind::ReleaseKey { note }
                        }
                        crustywad::audio::MusEventKind::PressKey {
                            note,
                            velocity,
                        } => MusEventKind::PressKey { note, velocity },
                        crustywad::audio::MusEventKind::PitchWheel {
                            value,
                        } => MusEventKind::PitchWheel { value },
                        crustywad::audio::MusEventKind::SystemEvent {
                            controller,
                        } => MusEventKind::SystemEvent { controller },
                        crustywad::audio::MusEventKind::ChangeController {
                            controller,
                            value,
                        } => {
                            MusEventKind::ChangeController { controller, value }
                        }
                        crustywad::audio::MusEventKind::ScoreEnd => {
                            MusEventKind::ScoreEnd
                        }
                    },
                    delay: event.delay,
                })
                .collect(),
        })
    }

    /// Returns the declared score-stream length in bytes.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub const fn score_length(&self) -> u16 {
        self.score_length
    }
    /// Returns the event-stream offset in the source lump.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub const fn score_start(&self) -> u16 {
        self.score_start
    }
    /// Returns the declared primary channel count.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub const fn primary_channels(&self) -> u16 {
        self.primary_channels
    }
    /// Returns the declared secondary channel count.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub const fn secondary_channels(&self) -> u16 {
        self.secondary_channels
    }
    /// Returns the reserved MUS header word, normally zero.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub const fn reserved(&self) -> u16 {
        self.reserved
    }
    /// Returns instrument patch numbers, or an empty slice when the declared
    /// table does not fit before the score stream or inside the lump.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub fn instruments(&self) -> &[u16] {
        &self.instruments
    }
    /// Returns decoded events, including the terminal event when present.
    /// See [`ResourceStore::decode_mus_score`] for an example.
    #[must_use]
    pub fn events(&self) -> &[MusEvent] {
        &self.events
    }
}

#[derive(Debug, thiserror::Error)]
enum MusScoreError {
    #[error("{0}")]
    Parse(#[source] crustywad::audio::AudioError),
    #[error("MUS header is truncated at {0} bytes; expected at least 16")]
    TruncatedInstrumentHeader(usize),
}

/// Decoded unsigned 8-bit mono PCM samples from a DMX sound lump.
///
/// The sound owns its data and can outlive its store. See
/// [`ResourceStore::decode_dmx_sound`] for an example.
pub struct DmxSound(crustywad::audio::DmxSound);

impl DmxSound {
    fn decode(bytes: &[u8]) -> Result<Self, DmxSoundError> {
        let parsed = crustywad::audio::DmxSound::parse(
            bytes,
            &crustywad::ParseOptions::strict(),
        )
        .map_err(DmxSoundError::Parse)?;
        if parsed.sample_rate() == 0 {
            return Err(DmxSoundError::ZeroSampleRate);
        }
        // QUIRK: DMX skips short sounds. Use Chocolate Doom's CacheSFX cutoff.
        if parsed.length() <= 48 {
            return Err(DmxSoundError::UnplayableLength(parsed.length()));
        }
        Ok(Self(parsed))
    }

    /// Returns the nonzero sample rate in hertz.
    /// See [`ResourceStore::decode_dmx_sound`] for an example.
    #[must_use]
    pub fn sample_rate(&self) -> u16 {
        self.0.sample_rate()
    }

    /// Borrows the unsigned 8-bit mono samples, excluding the 16 bytes
    /// of padding at each end of the declared body.
    /// See [`ResourceStore::decode_dmx_sound`] for an example.
    #[must_use]
    pub fn samples(&self) -> &[u8] {
        self.0.samples()
    }
}

impl std::fmt::Debug for DmxSound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DmxSound")
            .field("sample_rate", &self.sample_rate())
            .field("sample_count", &self.samples().len())
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
enum DmxSoundError {
    #[error("{0}")]
    Parse(#[source] crustywad::audio::AudioError),
    #[error("sample rate is zero")]
    ZeroSampleRate,
    #[error(
        "declared sample length {0} is not playable (must exceed 48 bytes)"
    )]
    UnplayableLength(u32),
}

impl ResourceStore {
    /// Decodes one DMX digital sound effect.
    ///
    /// Pass an ID from this store, as for [`Self::bytes`]. Decoding copies
    /// the declared body once, including padding. Bytes beyond it are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::AudioDecode`] for malformed or unplayable
    /// DMX data (including a zero rate or declared length at most 48 bytes).
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let name = LumpName::parse("DSPISTOL")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let sound = store.decode_dmx_sound(id)?;
    ///     println!("{} Hz, {} samples", sound.sample_rate(), sound.samples().len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn decode_dmx_sound(
        &self,
        id: ResourceId,
    ) -> Result<DmxSound, ResourceError> {
        DmxSound::decode(self.bytes(id)?)
            .map_err(|error| self.audio_error(id, "DMX sound", error))
    }

    /// Strictly decodes one MUS music lump into its header and typed events.
    ///
    /// The decoded score owns its event and instrument buffers and can outlive
    /// this store. The parser walks events to the score-end marker; declared
    /// score-length overruns are accepted. An unreadable instrument table is
    /// represented by an empty instrument slice. Malformed event streams and
    /// headers shorter than 16 bytes fail.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::AudioDecode`] for malformed MUS data.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let name = LumpName::parse("D_E1M1")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let score = store.decode_mus_score(id)?;
    ///     println!("{} events", score.events().len());
    ///     println!("instruments {:?}", score.instruments());
    ///
    ///     // The header as stored. Playback needs none of it.
    ///     println!("{} bytes from {}", score.score_length(), score.score_start());
    ///     println!("{} and {} channels", score.primary_channels(), score.secondary_channels());
    ///     assert_eq!(score.reserved(), 0);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn decode_mus_score(
        &self,
        id: ResourceId,
    ) -> Result<MusScore, ResourceError> {
        MusScore::decode(self.bytes(id)?)
            .map_err(|error| self.audio_error(id, "MUS music", error))
    }
}
