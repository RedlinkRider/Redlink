//! Decodes `GENMIDI` instrument banks for OPL music.

use crate::{ResourceError, ResourceId, ResourceStore};

/// Raw OPL operator register values from one `GENMIDI` voice.
/// See [`ResourceStore::decode_genmidi`] for the bank workflow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenmidiOperator {
    /// Tremolo, vibrato, sustain, key-scale-rate and multiplier register.
    pub tremolo: u8,
    /// Attack and decay-rate register.
    pub attack: u8,
    /// Sustain and release-rate register.
    pub sustain: u8,
    /// Waveform-select register.
    pub waveform: u8,
    /// Key-scale-level register.
    pub scale: u8,
    /// Output-level register.
    pub level: u8,
}

/// One OPL voice in a `GENMIDI` instrument record.
/// See [`ResourceStore::decode_genmidi`] for the bank workflow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenmidiVoice {
    /// Modulator operator registers.
    pub modulator: GenmidiOperator,
    /// Feedback and connection register.
    pub feedback: u8,
    /// Carrier operator registers.
    pub carrier: GenmidiOperator,
    /// Reserved byte ignored by the engine.
    pub unused: u8,
    /// Signed base-note offset.
    pub base_note_offset: i16,
}

/// One melodic or percussion instrument record.
/// See [`ResourceStore::decode_genmidi`] for the bank workflow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenmidiInstrument {
    /// Flags: bit 0 means fixed pitch and bit 2 means double voice.
    pub flags: u16,
    /// Raw fine-tuning byte.
    pub fine_tuning: u8,
    /// MIDI note used by a fixed-pitch instrument.
    pub fixed_note: u8,
    /// The two OPL voices.
    pub voices: [GenmidiVoice; 2],
}

impl GenmidiInstrument {
    /// Whether flags bit 0 marks this instrument as fixed pitch. See
    /// [`ResourceStore::decode_genmidi`] for the bank workflow.
    /// See the [example](crate::ResourceStore::decode_genmidi).
    #[must_use]
    pub const fn is_fixed_pitch(&self) -> bool {
        self.flags & 1 != 0
    }

    /// Whether flags bit 2 marks both voices as active. See
    /// [`ResourceStore::decode_genmidi`] for the bank workflow.
    /// See the [example](crate::ResourceStore::decode_genmidi).
    #[must_use]
    pub const fn is_double_voice(&self) -> bool {
        self.flags & 4 != 0
    }
}

/// An owned `GENMIDI` OPL instrument bank.
///
/// A strict decode contains 128 melodic instruments and 47 percussion
/// instruments, with corresponding names. See
/// [`ResourceStore::decode_genmidi`] for a caller example.
pub struct GenmidiBank {
    instruments: Vec<GenmidiInstrument>,
    percussion: Vec<GenmidiInstrument>,
    instrument_names: Vec<String>,
    percussion_names: Vec<String>,
}

impl GenmidiBank {
    fn decode(bytes: &[u8]) -> Result<Self, crustywad::audio::AudioError> {
        let parsed = crustywad::audio::Genmidi::parse(
            bytes,
            &crustywad::ParseOptions::strict(),
        )?;
        Ok(Self {
            instruments: parsed
                .instruments()
                .iter()
                .map(convert_instrument)
                .collect(),
            percussion: parsed
                .percussion()
                .iter()
                .map(convert_instrument)
                .collect(),
            instrument_names: parsed.instrument_names().to_vec(),
            percussion_names: parsed.percussion_names().to_vec(),
        })
    }

    /// Returns melodic instruments in MIDI program order (128 entries).
    /// See [`ResourceStore::decode_genmidi`] for an example.
    #[must_use]
    pub fn instruments(&self) -> &[GenmidiInstrument] {
        &self.instruments
    }

    /// Returns percussion instruments in MIDI percussion-note order (47 entries).
    /// See [`ResourceStore::decode_genmidi`] for an example.
    #[must_use]
    pub fn percussion(&self) -> &[GenmidiInstrument] {
        &self.percussion
    }

    /// Returns melodic names aligned with [`Self::instruments`].
    /// See [`ResourceStore::decode_genmidi`] for an example.
    #[must_use]
    pub fn instrument_names(&self) -> &[String] {
        &self.instrument_names
    }

    /// Returns percussion names aligned with [`Self::percussion`].
    /// See [`ResourceStore::decode_genmidi`] for an example.
    #[must_use]
    pub fn percussion_names(&self) -> &[String] {
        &self.percussion_names
    }
}

impl std::fmt::Debug for GenmidiBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GenmidiBank")
            .field("instruments", &self.instruments.len())
            .field("percussion", &self.percussion.len())
            .finish()
    }
}

fn convert_instrument(
    value: &crustywad::audio::GenmidiInstrument,
) -> GenmidiInstrument {
    GenmidiInstrument {
        flags: value.flags,
        fine_tuning: value.fine_tuning,
        fixed_note: value.fixed_note,
        voices: value.voices.map(|voice| GenmidiVoice {
            modulator: convert_operator(voice.modulator),
            feedback: voice.feedback,
            carrier: convert_operator(voice.carrier),
            unused: voice.unused,
            base_note_offset: voice.base_note_offset,
        }),
    }
}

fn convert_operator(value: crustywad::audio::GenmidiOp) -> GenmidiOperator {
    GenmidiOperator {
        tremolo: value.tremolo,
        attack: value.attack,
        sustain: value.sustain,
        waveform: value.waveform,
        scale: value.scale,
        level: value.level,
    }
}

impl ResourceStore {
    /// Strictly decodes a `GENMIDI` OPL instrument bank.
    ///
    /// The bank owns its records and names independently of this store. The
    /// parser requires the `#OPL_II#` signature and the full 11908-byte bank;
    /// trailing bytes are accepted as slack.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] when the ID cannot be
    /// resolved in this store, or [`ResourceError::AudioDecode`] for an invalid
    /// signature or truncated bank.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let name = LumpName::parse("GENMIDI")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let bank = store.decode_genmidi(id)?;
    ///     println!("{} melodic instruments", bank.instruments().len());
    ///     for (name, sound) in bank.percussion_names().iter().zip(bank.percussion()) {
    ///         println!("{name}: fixed pitch {}", sound.is_fixed_pitch());
    ///     }
    ///     let doubled = bank.instruments().iter().filter(|sound| sound.is_double_voice());
    ///     println!("{} of {:?} use two voices", doubled.count(), bank.instrument_names());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn decode_genmidi(
        &self,
        id: ResourceId,
    ) -> Result<GenmidiBank, ResourceError> {
        GenmidiBank::decode(self.bytes(id)?)
            .map_err(|error| self.audio_error(id, "GENMIDI", error))
    }
}
