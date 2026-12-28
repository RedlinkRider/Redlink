//! Damage to the player, from monsters and from the sector underfoot.

use super::PlayerBody;
use crate::level::{MapPoint, RuntimeLevel};
use crate::specials::{DeadlyFloor, ExitKind, SectorDamage, SuitProtection};
use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

/// Most damage the pain flash remembers. Source: `100` in `P_DamageMobj`.
const MAX_DAMAGE_COUNT: u8 = 100;
/// Hit points a floor that kills at once takes. Source: MBF21's
/// `P_PlayerInSpecialSector`.
const DEADLY_FLOOR_DAMAGE: u16 = 10_000;
/// Level tics between hits from a damaging floor. Source: `leveltime & 0x1f`.
const SECTOR_DAMAGE_TICS: u32 = 32;
/// Chance out of 256 that a radiation suit leaks. Source: `P_Random() < 5`.
const SUIT_LEAK_CHANCE: u8 = 5;
/// Damage that invulnerability cannot stop, nor Doom's god mode. Source:
/// `P_DamageMobj`.
const UNBLOCKABLE_DAMAGE: u16 = 1000;
/// Tics from a normal death blow to the death sound, which plays as the second
/// death state starts. The first state's tics are not shortened by a random
/// draw here. Source: `S_PLAY_DIE1` and `A_PlayerScream`.
const DEATH_SOUND_TICS: u8 = 10;
/// Tics from a gib death blow to its sound, which plays as the second gib state
/// starts. Source: `S_PLAY_XDIE1` and `A_XScream`.
const GIB_SOUND_TICS: u8 = 5;
/// Health below which the player gibs: minus the spawn health of 100.
/// Source: `P_KillMobj`.
const GIB_HEALTH: i32 = -100;
/// Health below which a commercial game plays the high death sound. Source:
/// `A_PlayerScream`.
const HIGH_DEATH_SOUND_HEALTH: i32 = -50;

/// A player death sound waiting for its death state to start.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct DeathSound {
    /// Level tics left before the sound plays.
    tics_left: u8,
    /// Health after the death blow, which picks the high sound.
    health: i32,
    /// Whether the blow gibbed the player, which picks the gib sound.
    gib: bool,
}

impl DeathSound {
    /// The sound for this death in a game that is commercial or not.
    fn sound(self, commercial: bool) -> SoundEffect {
        if self.gib {
            SoundEffect::Monster("DSSLOP")
        } else if commercial && self.health < HIGH_DEATH_SOUND_HEALTH {
            SoundEffect::PlayerDeathHigh
        } else {
            SoundEffect::PlayerDeath
        }
    }
}

impl PlayerBody {
    /// Applies damage after invulnerability and armor. Returns health lost.
    /// See the [example](crate::PlayerInventory).
    pub fn apply_damage(&mut self, amount: u16) -> u16 {
        self.apply_damage_from(amount, None)
    }

    /// Applies damage from a monster standing at `attacker`, or from none.
    /// See the [example](Self).
    pub fn apply_damage_from(
        &mut self,
        amount: u16,
        attacker: Option<MapPoint>,
    ) -> u16 {
        let amount = if self.in_exit_sector {
            amount.min(self.inventory.health.saturating_sub(1))
        } else {
            amount
        };
        let god_mode = self.inventory.god_mode;
        if amount < UNBLOCKABLE_DAMAGE
            && (god_mode || self.inventory.powers.invulnerability_tics > 0)
            || god_mode && self.absolute_god_mode
        {
            return 0;
        }
        self.attacker = attacker;
        let health = self.inventory.health;
        let (lost, taken) = self.inventory.apply_damage(amount);
        if lost > 0 {
            self.record_damage_sound(health, taken);
        }
        let count = u16::from(self.damage_count).saturating_add(taken);
        self.damage_count =
            u8::try_from(count.min(MAX_DAMAGE_COUNT.into())).unwrap_or(0);
        lost
    }

    /// Queues the sound for damage that took health: pain while the player
    /// lives, else the death sound. Source: `P_DamageMobj`.
    fn record_damage_sound(&mut self, health: u16, taken: u16) {
        // Pain is always queued: classic rolls P_Random against painchance
        // 255, which fails only on a draw of 255, and that roll is not drawn.
        let after = i32::from(health) - i32::from(taken);
        if after > 0 {
            self.pending_sound = Some(SoundEffect::PlayerPain);
            return;
        }
        let gib = after < GIB_HEALTH;
        let tics = if gib { GIB_SOUND_TICS } else { DEATH_SOUND_TICS };
        self.death_sound =
            Some(DeathSound { tics_left: tics, health: after, gib });
    }

    /// Takes the player sound due this world tic: a pain queued by damage, or a
    /// death sound whose second death state starts. Call once per world tic the
    /// player is stepped.
    pub(crate) fn take_damage_sound(
        &mut self,
        level: &RuntimeLevel,
    ) -> Option<SoundEffect> {
        if let Some(death) = self.death_sound.as_mut() {
            if death.tics_left == 0 {
                let sound = death.sound(level.is_commercial());
                self.death_sound = None;
                return Some(sound);
            }
            death.tics_left -= 1;
        }
        self.pending_sound.take()
    }

    /// Applies the special of the sector a live player stands on for one
    /// world tic: a secret found, damage every 32 tics of level time, and on
    /// an exit sector Doom's god mode off and an exit once health is 10 or less.
    /// A deadly floor kills at once. Returns the exit to take, if any. Source:
    /// `P_PlayerInSpecialSector`.
    pub(crate) fn sector_tic(
        &mut self,
        level: &mut RuntimeLevel,
    ) -> Option<ExitKind> {
        if !self.is_alive() {
            return None;
        }
        self.absolute_god_mode = !level.profile().god_mode_has_limits();
        let sector_id = level.point_sector(self.position).ok();
        if let Some(id) = sector_id
            && level.sector(id).is_some_and(|sector| {
                self.grounded && self.feet_z <= sector.floor_height
            })
        {
            level.find_secret(id);
        }
        let sector = sector_id.and_then(|id| level.sector(id));
        self.in_exit_sector = sector
            .and_then(|sector| sector.special.damage)
            .is_some_and(|damage| damage.ends_level);
        let special = sector
            .filter(|sector| {
                self.grounded && self.feet_z <= sector.floor_height
            })
            .map(|sector| sector.special)?;
        if let Some(floor) = special.deadly_floor {
            return self.touch_deadly_floor(floor, level);
        }
        let damage = special.damage?;
        if damage.ends_level && !self.absolute_god_mode {
            self.inventory.god_mode = false;
        }
        let stopped = self.suit_stops(damage, level);
        if !stopped && level.level_tics().is_multiple_of(SECTOR_DAMAGE_TICS) {
            self.apply_damage(level.player_damage(damage.amount));
        }
        (damage.ends_level && self.is_alive() && self.inventory.health <= 10)
            .then_some(ExitKind::Normal)
    }

    /// Kills the player on `floor`, as far as it can, and returns the exit it
    /// opens, which god mode does not stop.
    fn touch_deadly_floor(
        &mut self,
        floor: DeadlyFloor,
        level: &RuntimeLevel,
    ) -> Option<ExitKind> {
        let powers = &self.inventory.powers;
        let protected =
            powers.radiation_suit_tics > 0 || powers.invulnerability_tics > 0;
        if floor != DeadlyFloor::Unprotected || !protected {
            self.apply_damage(level.player_damage(DEADLY_FLOOR_DAMAGE));
        }
        match floor {
            DeadlyFloor::Exit(exit) => Some(exit),
            DeadlyFloor::Unprotected | DeadlyFloor::Always => None,
        }
    }

    /// Whether a radiation suit stops this tic's `damage`; it leaks on some
    /// floors. Draws a random number even on tics that deal no damage, as
    /// the original does.
    fn suit_stops(
        &self,
        damage: SectorDamage,
        level: &mut RuntimeLevel,
    ) -> bool {
        self.inventory.powers.radiation_suit_tics > 0
            && match damage.suit {
                SuitProtection::Full => true,
                SuitProtection::Partial => {
                    level.random_mut().byte() >= SUIT_LEAK_CHANCE
                }
                SuitProtection::None => false,
            }
    }
}
