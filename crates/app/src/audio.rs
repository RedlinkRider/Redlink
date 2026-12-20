use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use redlink_audio::{
    AudioOutput, DmxSound, MusicPlayer, MusicScore, SoundOrigin,
};
use redlink_definitions::SoundEffect;
use redlink_resources::{
    GenmidiBank, LumpName, LumpNameError, Namespace, ResourceError, ResourceId,
    ResourceStore,
};
use tracing::{info, warn};

const MAX_EFFECT_CHANNELS: usize = 32;
const DEVICE_RETRY_DELAY: Duration = Duration::from_secs(5);
const WEAPON_SOUND_PRIORITY: u16 = 64;

#[derive(Clone, Debug)]
struct MusicKey {
    store: Arc<ResourceStore>,
    id: ResourceId,
}

impl PartialEq for MusicKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.store, &other.store) && self.id == other.id
    }
}

#[derive(Debug)]
struct BankCache {
    store: Arc<ResourceStore>,
    id: ResourceId,
    bank: Arc<GenmidiBank>,
}

#[derive(Debug)]
struct SoundCache {
    store: Arc<ResourceStore>,
    sounds: Vec<(ResourceId, Arc<DmxSound>)>,
}

#[derive(Debug, thiserror::Error)]
enum MusicLoadError {
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error(transparent)]
    LumpName(#[from] LumpNameError),
    #[error(transparent)]
    Score(#[from] redlink_audio::MusicScoreError),
    #[error("the selected WAD has no GENMIDI lump")]
    MissingBank,
    #[error("music lump is neither MUS nor Standard MIDI")]
    UnknownFormat,
}

/// Native music output and resource decoding owned by the window thread.
///
/// Parsing, score conversion, synth construction and player retirement happen
/// outside the real-time output callback.
#[derive(Debug)]
pub(crate) struct AudioManager {
    disabled: bool,
    no_sfx: bool,
    no_music: bool,
    output: Option<AudioOutput>,
    retry_after: Option<Instant>,
    current: Option<MusicKey>,
    failed: Option<MusicKey>,
    bank: Option<BankCache>,
    sounds: Option<SoundCache>,
    next_world_sound: u64,
    volumes: [u8; 3],
    applied_volumes: Option<[u8; 3]>,
}

/// Mixer origin key of the player.
const PLAYER_ORIGIN: u64 = 1;
/// First key the audio manager hands out to anonymous sounds.
const ANONYMOUS_ORIGIN_START: u64 = 2;
/// Anonymous keys wrap before this key, so they never reach a sector key.
const ANONYMOUS_ORIGIN_END: u64 = 1 << 62;
/// Bit that marks a sector key: `1 << 62` plus the sector index.
const SECTOR_ORIGIN_BIT: u64 = 1 << 62;

/// Maps an engine sound origin to a mixer origin key.
///
/// Key layout: bit 63 set for an actor (`ActorId::sound_origin_key`), bit 62
/// set for a sector (plus its index), key 1 for the player, and keys from 2
/// up to bit 62 for anonymous sounds. Anonymous sounds get `None`, so the
/// audio manager gives each one a fresh key and nothing replaces it.
pub(crate) fn mixer_origin(
    origin: redlink_engine::SoundOrigin,
) -> Option<SoundOrigin> {
    let key = match origin {
        redlink_engine::SoundOrigin::Actor(id) => id.sound_origin_key(),
        redlink_engine::SoundOrigin::Sector(sector) => {
            SECTOR_ORIGIN_BIT | sector.index() as u64
        }
        redlink_engine::SoundOrigin::Player => PLAYER_ORIGIN,
        redlink_engine::SoundOrigin::Anonymous => return None,
    };
    Some(SoundOrigin::new(key))
}

impl AudioManager {
    pub(crate) fn play_game_effect(
        &mut self,
        store: Arc<ResourceStore>,
        effect: SoundEffect,
        origin: Option<SoundOrigin>,
        gain: [f32; 2],
    ) {
        if self.disabled || self.no_sfx {
            return;
        }
        let Ok(name) = LumpName::parse(effect.digital_lump()) else {
            return;
        };
        let Some(id) = store.find(Namespace::Global, name) else {
            return;
        };
        let origin = origin.unwrap_or_else(|| {
            let origin = SoundOrigin::new(self.next_world_sound);
            self.next_world_sound += 1;
            if self.next_world_sound == ANONYMOUS_ORIGIN_END {
                self.next_world_sound = ANONYMOUS_ORIGIN_START;
            }
            origin
        });
        self.play_effect(store, id, origin, gain);
    }

    pub(crate) fn new(disabled: bool, no_music: bool, no_sfx: bool) -> Self {
        Self {
            disabled,
            no_sfx,
            no_music,
            output: None,
            retry_after: None,
            current: None,
            failed: None,
            bank: None,
            sounds: None,
            next_world_sound: ANONYMOUS_ORIGIN_START,
            volumes: [100; 3],
            applied_volumes: None,
        }
    }

    pub(crate) fn set_volumes(&mut self, volumes: [u8; 3]) {
        self.volumes = volumes;
        if self.applied_volumes == Some(volumes) {
            return;
        }
        let Some(output) = self.output.as_mut() else { return };
        let [master, music, effects] =
            volumes.map(|value| f32::from(value) / 100.0);
        let result = output
            .set_master_gain(master)
            .and_then(|()| output.set_music_gain(music))
            .and_then(|()| {
                output.set_effects_gain(if self.no_sfx { 0.0 } else { effects })
            });
        if result.is_ok() {
            self.applied_volumes = Some(volumes);
        }
    }

    /// Synchronizes output with the session's current music selection.
    pub(crate) fn sync(
        &mut self,
        selected: Option<(Arc<ResourceStore>, ResourceId)>,
    ) {
        let selected = selected.map(|(store, id)| MusicKey { store, id });
        self.check_stream();
        if self.disabled || self.no_music {
            self.stop_current();
            return;
        }
        let Some(key) = selected else {
            self.failed = None;
            self.stop_current();
            return;
        };
        if self.current.as_ref() == Some(&key)
            || self.failed.as_ref() == Some(&key)
        {
            return;
        }
        if self.output.is_none() && !self.open_output() {
            return;
        }
        let Some(output) = self.output.as_ref() else { return };
        let rate = output.sample_rate();
        let player = match self.load_player(&key, rate) {
            Ok(player) => player,
            Err(error) => {
                warn!(
                    resource = ?key.id,
                    source = key.store.original_name(key.id),
                    %error,
                    "could not load selected music"
                );
                self.failed = Some(key);
                return;
            }
        };
        let Some(output) = self.output.as_mut() else { return };
        match output.start_music(player) {
            Ok(()) => {
                let info = key.store.info(key.id);
                info!(
                    resource = ?key.id,
                    name = ?info.map(|info| info.name),
                    source = key.store.mount_source(key.id.mount()),
                    "music track started"
                );
                self.current = Some(key);
                self.failed = None;
            }
            Err(error) => warn!(%error, "could not start selected music"),
        }
    }

    fn open_output(&mut self) -> bool {
        let now = Instant::now();
        if self.retry_after.is_some_and(|retry_after| now < retry_after) {
            return false;
        }
        let channels =
            NonZeroUsize::new(MAX_EFFECT_CHANNELS).unwrap_or(NonZeroUsize::MIN);
        match AudioOutput::open_default(channels) {
            Ok(output) => {
                let sample_rate = output.sample_rate();
                self.output = Some(output);
                self.applied_volumes = None;
                self.set_volumes(self.volumes);
                self.retry_after = None;
                info!(sample_rate, "native audio output opened");
                true
            }
            Err(error) => {
                warn!(%error, "audio output is unavailable; music will retry");
                self.retry_after = Some(now + DEVICE_RETRY_DELAY);
                false
            }
        }
    }

    fn check_stream(&mut self) {
        if self.output.as_ref().is_some_and(AudioOutput::stream_failed) {
            warn!("audio stream failed; music output will retry");
            self.output = None;
            self.current = None;
            self.sounds = None;
            self.retry_after = Some(Instant::now() + DEVICE_RETRY_DELAY);
        }
    }

    /// Plays a decoded effect if sound effects are enabled and audible.
    fn play_effect(
        &mut self,
        store: Arc<ResourceStore>,
        id: ResourceId,
        origin: SoundOrigin,
        gain: [f32; 2],
    ) {
        if self.disabled || self.no_sfx {
            return;
        }
        if self.output.is_none() && !self.open_output() {
            return;
        }
        let sound = match self.load_sound(store, id) {
            Ok(sound) => sound,
            Err(error) => {
                warn!(resource = ?id, %error, "could not load sound effect");
                return;
            }
        };
        if let Some(output) = self.output.as_mut()
            && let Err(error) =
                output.play(sound, gain, origin, WEAPON_SOUND_PRIORITY, 1.0)
        {
            warn!(%error, "could not queue sound effect");
        }
    }

    fn load_sound(
        &mut self,
        store: Arc<ResourceStore>,
        id: ResourceId,
    ) -> Result<Arc<DmxSound>, ResourceError> {
        if self
            .sounds
            .as_ref()
            .is_none_or(|cache| !Arc::ptr_eq(&cache.store, &store))
        {
            self.sounds = None;
        }
        let cache = self.sounds.get_or_insert_with(|| SoundCache {
            store: Arc::clone(&store),
            sounds: Vec::new(),
        });
        if let Some((_, sound)) =
            cache.sounds.iter().find(|(cached, _)| *cached == id)
        {
            return Ok(Arc::clone(sound));
        }
        let sound = Arc::new(store.decode_dmx_sound(id)?);
        cache.sounds.push((id, Arc::clone(&sound)));
        Ok(sound)
    }

    fn stop_current(&mut self) {
        if self.current.is_none() {
            return;
        }
        let Some(output) = self.output.as_mut() else {
            self.current = None;
            return;
        };
        match output.stop_music() {
            Ok(()) => self.current = None,
            Err(error) => warn!(%error, "could not stop prior music yet"),
        }
    }

    fn load_player(
        &mut self,
        key: &MusicKey,
        sample_rate: u32,
    ) -> Result<MusicPlayer, MusicLoadError> {
        let bytes = key.store.bytes(key.id)?;
        let score = if bytes.starts_with(b"MUS\x1a") {
            let source = key.store.decode_mus_score(key.id)?;
            MusicScore::from_mus(&source, sample_rate)?
        } else if bytes.starts_with(b"MThd") {
            let source = key.store.decode_midi_score(key.id)?;
            MusicScore::from_midi(&source, sample_rate)?
        } else {
            return Err(MusicLoadError::UnknownFormat);
        };
        let bank = self.load_bank(&key.store)?;
        Ok(MusicPlayer::opl(Arc::new(score), bank, true))
    }

    fn load_bank(
        &mut self,
        store: &Arc<ResourceStore>,
    ) -> Result<Arc<GenmidiBank>, MusicLoadError> {
        let name = LumpName::parse("GENMIDI")?;
        let id = store
            .find(Namespace::Global, name)
            .ok_or(MusicLoadError::MissingBank)?;
        if let Some(cache) = &self.bank
            && Arc::ptr_eq(&cache.store, store)
            && cache.id == id
        {
            return Ok(Arc::clone(&cache.bank));
        }
        let bank = Arc::new(store.decode_genmidi(id)?);
        self.bank = Some(BankCache {
            store: Arc::clone(store),
            id,
            bank: Arc::clone(&bank),
        });
        Ok(bank)
    }
}

#[cfg(test)]
mod tests {
    use redlink_engine::SoundOrigin as EngineOrigin;

    use super::*;

    #[test]
    fn player_and_anonymous_origins_map_to_their_keys() {
        assert_eq!(
            mixer_origin(EngineOrigin::Player),
            Some(SoundOrigin::new(1))
        );
        assert_eq!(mixer_origin(EngineOrigin::Anonymous), None);
    }
}
