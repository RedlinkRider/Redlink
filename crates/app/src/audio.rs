//! The native audio manager: starts music and sound effects, keeps the decoded
//! ones, and follows moving sound sources.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use redlink_audio::{
    AudioOutput, DmxSound, MusicPlayer, MusicScore, SoundOrigin,
};
use redlink_definitions::{SoundEffect, SoundPriority};
use redlink_resources::{
    GenmidiBank, LumpName, LumpNameError, Namespace, ResourceError, ResourceId,
    ResourceStore,
};
use tracing::{debug, info, warn};

use crate::session::MusicSelection;

const MAX_EFFECT_CHANNELS: usize = 32;
const DEVICE_RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
struct MusicKey {
    store: Arc<ResourceStore>,
    id: ResourceId,
    looping: bool,
    /// A new value starts the same track over.
    start: u32,
}

impl PartialEq for MusicKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.store, &other.store)
            && self.id == other.id
            && self.looping == other.looping
            && self.start == other.start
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

/// A positional effect that may still be playing, kept so its gains follow
/// its source.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PositionalSound {
    key: SoundOrigin,
    origin: redlink_engine::SoundOrigin,
    position: [f64; 2],
    /// Gains last sent to the mixer, so an unchanged gain is not sent again.
    gain: [f32; 2],
    /// Whether the origin is an actor, whose removal can cut the sound.
    from_actor: bool,
    ends: Instant,
}

/// A mixer change for one tracked effect.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PositionalUpdate {
    Gain(SoundOrigin, [f32; 2]),
    Stop(SoundOrigin),
}

/// Positional effects in start order, at most one per mixer key.
#[derive(Debug, Default)]
struct PositionalSounds {
    sounds: Vec<PositionalSound>,
}

impl PositionalSounds {
    /// Tracks a sound, replacing any tracked sound with the same key. The
    /// oldest entry is dropped when the list is full.
    fn track(&mut self, sound: PositionalSound) {
        self.forget(sound.key);
        if self.sounds.len() == MAX_EFFECT_CHANNELS {
            self.sounds.remove(0);
        }
        self.sounds.push(sound);
    }

    fn forget(&mut self, key: SoundOrigin) {
        self.sounds.retain(|sound| sound.key != key);
    }

    /// Recomputes each tracked gain for `listener` (position and facing).
    ///
    /// A sound past its end is dropped without a mixer change. An origin
    /// without a position keeps its last one, unless `cut_on_removal` is set
    /// and it is an actor, which stops the sound and drops it. A gain out of
    /// hearing range stops the sound and drops it.
    fn update(
        &mut self,
        now: Instant,
        listener: ([f64; 2], f64),
        cut_on_removal: bool,
        map_eight: bool,
        position_of: impl Fn(redlink_engine::SoundOrigin) -> Option<[f64; 2]>,
        mut apply: impl FnMut(PositionalUpdate),
    ) {
        self.sounds.retain_mut(|sound| {
            if sound.ends <= now {
                return false;
            }
            match position_of(sound.origin) {
                Some(position) => sound.position = position,
                None if cut_on_removal && sound.from_actor => {
                    apply(PositionalUpdate::Stop(sound.key));
                    return false;
                }
                None => {}
            }
            match redlink_audio::spatial_gains_for_level(
                listener.0,
                listener.1,
                sound.position,
                map_eight,
            ) {
                Some(gain) => {
                    if gain != sound.gain {
                        sound.gain = gain;
                        apply(PositionalUpdate::Gain(sound.key, gain));
                    }
                    true
                }
                None => {
                    apply(PositionalUpdate::Stop(sound.key));
                    false
                }
            }
        });
    }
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
    positional: PositionalSounds,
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

/// Mixer priority of a priority group: lower numbers keep their channel.
const fn mixer_priority(priority: SoundPriority) -> u16 {
    match priority {
        SoundPriority::Interface => 0,
        SoundPriority::Player => 64,
        SoundPriority::Event => 128,
        SoundPriority::Ambient => 192,
    }
}

impl AudioManager {
    /// Starts a game effect at `priority` and returns its mixer key with its
    /// length, or `None` when it did not start.
    pub(crate) fn play_game_effect(
        &mut self,
        store: Arc<ResourceStore>,
        effect: SoundEffect,
        origin: Option<SoundOrigin>,
        gain: [f32; 2],
        priority: SoundPriority,
    ) -> Option<(SoundOrigin, Duration)> {
        if self.disabled || self.no_sfx {
            return None;
        }
        let lump = store.game_definitions().effect_lump(effect);
        let name = LumpName::parse(lump).ok()?;
        let id = store.find(Namespace::Global, name)?;
        let origin = origin.unwrap_or_else(|| {
            let origin = SoundOrigin::new(self.next_world_sound);
            self.next_world_sound += 1;
            if self.next_world_sound == ANONYMOUS_ORIGIN_END {
                self.next_world_sound = ANONYMOUS_ORIGIN_START;
            }
            origin
        });
        self.play_effect(store, id, origin, gain, mixer_priority(priority))
            .map(|length| (origin, length))
    }

    /// Records a started game effect so its gains follow its source.
    ///
    /// A centered effect replaces its key in the mixer, so it also drops any
    /// tracked sound with that key.
    pub(crate) fn track(
        &mut self,
        (key, length): (SoundOrigin, Duration),
        origin: redlink_engine::SoundOrigin,
        position: Option<[f64; 2]>,
        gain: [f32; 2],
        now: Instant,
    ) {
        let Some(position) = position else {
            self.positional.forget(key);
            return;
        };
        self.positional.track(PositionalSound {
            key,
            origin,
            position,
            gain,
            from_actor: matches!(origin, redlink_engine::SoundOrigin::Actor(_)),
            ends: now + length,
        });
    }

    /// Recomputes the gains of tracked positional effects for the listener.
    ///
    /// `position_of` gives the current position of an origin, or `None` to
    /// keep its last one; with `cut_on_removal`, a removed actor's sound
    /// stops instead. Call it once per frame while the world advances.
    pub(crate) fn update_positional(
        &mut self,
        now: Instant,
        listener: ([f64; 2], f64),
        cut_on_removal: bool,
        map_eight: bool,
        position_of: impl Fn(redlink_engine::SoundOrigin) -> Option<[f64; 2]>,
    ) {
        let Self { output, positional, .. } = self;
        let Some(output) = output.as_mut() else {
            positional.sounds.clear();
            return;
        };
        positional.update(
            now,
            listener,
            cut_on_removal,
            map_eight,
            position_of,
            |update| {
                let result = match update {
                    PositionalUpdate::Gain(key, gain) => {
                        output.set_gain(key, gain)
                    }
                    PositionalUpdate::Stop(key) => output.stop(key),
                };
                if let Err(error) = result {
                    debug!(%error, "could not update positional sound");
                }
            },
        );
    }

    /// Whether game effects play; with `-nosound` or `-nosfx` they do not.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) const fn effects_enabled(&self) -> bool {
        !self.disabled && !self.no_sfx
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
            positional: PositionalSounds::default(),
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
    pub(crate) fn sync(&mut self, selected: Option<MusicSelection>) {
        let selected = selected.map(|music| MusicKey {
            store: music.store,
            id: music.id,
            looping: music.looping,
            start: music.start,
        });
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
            self.positional.sounds.clear();
            self.retry_after = Some(Instant::now() + DEVICE_RETRY_DELAY);
        }
    }

    /// Plays a decoded effect if sound effects are enabled and audible.
    ///
    /// Returns the sound's length when it was queued.
    fn play_effect(
        &mut self,
        store: Arc<ResourceStore>,
        id: ResourceId,
        origin: SoundOrigin,
        gain: [f32; 2],
        priority: u16,
    ) -> Option<Duration> {
        if self.disabled || self.no_sfx {
            return None;
        }
        if self.output.is_none() && !self.open_output() {
            return None;
        }
        let sound = match self.load_sound(store, id) {
            Ok(sound) => sound,
            Err(error) => {
                warn!(resource = ?id, %error, "could not load sound effect");
                return None;
            }
        };
        // DMX samples are one unsigned byte each, played at the source rate.
        let length = Duration::from_secs_f64(
            sound.samples().len() as f64 / f64::from(sound.sample_rate()),
        );
        let output = self.output.as_mut()?;
        match output.play(sound, gain, origin, priority, 1.0) {
            Ok(()) => Some(length),
            Err(error) => {
                warn!(%error, "could not queue sound effect");
                None
            }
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
        Ok(MusicPlayer::opl(Arc::new(score), bank, key.looping))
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
    fn more_important_groups_get_lower_mixer_priorities() {
        let groups = [
            SoundPriority::Interface,
            SoundPriority::Player,
            SoundPriority::Event,
            SoundPriority::Ambient,
        ];
        assert!(
            groups.windows(2).all(|pair| {
                mixer_priority(pair[0]) < mixer_priority(pair[1])
            })
        );
    }

    #[test]
    fn player_and_anonymous_origins_map_to_their_keys() {
        assert_eq!(
            mixer_origin(EngineOrigin::Player),
            Some(SoundOrigin::new(1))
        );
        assert_eq!(mixer_origin(EngineOrigin::Anonymous), None);
    }

    fn sound(
        key: u64,
        origin: EngineOrigin,
        x: f64,
        ends: Instant,
    ) -> PositionalSound {
        PositionalSound {
            key: SoundOrigin::new(key),
            origin,
            position: [x, 0.0],
            gain: [0.0; 2],
            from_actor: false,
            ends,
        }
    }

    /// Runs one pass with a listener at the origin facing +X, collecting the
    /// mixer changes.
    fn pass(
        sounds: &mut PositionalSounds,
        now: Instant,
        position_of: impl Fn(EngineOrigin) -> Option<[f64; 2]>,
    ) -> Vec<PositionalUpdate> {
        let mut updates = Vec::new();
        sounds.update(
            now,
            ([0.0, 0.0], 0.0),
            false,
            false,
            position_of,
            |update| {
                updates.push(update);
            },
        );
        updates
    }

    #[test]
    fn gain_follows_a_moved_source() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 100.0, ends));
        let near = pass(&mut sounds, now, |_| Some([100.0, 0.0]));
        let far = pass(&mut sounds, now, |_| Some([900.0, 0.0]));
        let (PositionalUpdate::Gain(_, near), PositionalUpdate::Gain(_, far)) =
            (near[0], far[0])
        else {
            panic!("expected gains for a tracked sound");
        };
        assert!(far[0] < near[0], "moving away lowers the gain");
        assert_eq!(sounds.sounds.len(), 1);
    }

    #[test]
    fn sound_past_hearing_range_is_stopped_and_dropped() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 0.0, ends));
        let updates = pass(&mut sounds, now, |_| Some([2000.0, 0.0]));
        assert_eq!(updates, [PositionalUpdate::Stop(SoundOrigin::new(7))]);
        assert!(sounds.sounds.is_empty());
    }

    #[test]
    fn removed_source_keeps_its_last_position() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 300.0, ends));
        let moved = pass(&mut sounds, now, |_| Some([300.0, 0.0]));
        let removed = pass(&mut sounds, now, |_| None);
        assert_eq!(moved.len(), 1);
        assert!(removed.is_empty(), "the gain stays at the last position");
        assert_eq!(sounds.sounds[0].position, [300.0, 0.0]);
    }

    #[test]
    fn cut_on_removal_stops_a_removed_actor_sound() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        let actor = PositionalSound {
            from_actor: true,
            ..sound(7, EngineOrigin::Anonymous, 300.0, ends)
        };
        sounds.track(actor);
        let mut updates = Vec::new();
        sounds.update(
            now,
            ([0.0, 0.0], 0.0),
            true,
            false,
            |_| None,
            |update| {
                updates.push(update);
            },
        );
        assert_eq!(updates, [PositionalUpdate::Stop(SoundOrigin::new(7))]);
        assert!(sounds.sounds.is_empty());
    }

    #[test]
    fn cut_on_removal_spares_origins_that_are_not_actors() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 300.0, ends));
        sounds.track(sound(8, EngineOrigin::Player, 300.0, ends));
        pass(&mut sounds, now, |_| Some([300.0, 0.0]));
        let mut updates = Vec::new();
        sounds.update(
            now,
            ([0.0, 0.0], 0.0),
            true,
            false,
            |_| None,
            |update| {
                updates.push(update);
            },
        );
        assert!(updates.is_empty());
        assert_eq!(sounds.sounds.len(), 2);
    }

    #[test]
    fn expired_sound_is_dropped_without_a_mixer_change() {
        let now = Instant::now();
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 0.0, now));
        let updates = pass(&mut sounds, now, |_| Some([0.0, 0.0]));
        assert!(updates.is_empty());
        assert!(sounds.sounds.is_empty());
    }

    #[test]
    fn same_key_replaces_the_tracked_sound() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 100.0, ends));
        sounds.track(sound(7, EngineOrigin::Anonymous, 200.0, ends));
        assert_eq!(sounds.sounds.len(), 1);
        assert_eq!(sounds.sounds[0].position, [200.0, 0.0]);
    }

    #[test]
    fn an_unchanged_gain_is_not_sent_again() {
        let now = Instant::now();
        let ends = now + Duration::from_secs(10);
        let mut sounds = PositionalSounds::default();
        sounds.track(sound(7, EngineOrigin::Anonymous, 100.0, ends));
        assert_eq!(pass(&mut sounds, now, |_| None).len(), 1);
        assert!(pass(&mut sounds, now, |_| None).is_empty());
    }
}
