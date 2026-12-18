use crate::{ResourceError, ResourceId, ResourceStore};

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
}
