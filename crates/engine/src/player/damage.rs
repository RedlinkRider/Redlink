//! Damage to the player, from monsters and from the sector underfoot.

use super::PlayerBody;
use crate::level::{MapPoint, RuntimeLevel};
use crate::specials::{SectorDamage, SuitProtection};

/// Most damage the pain flash remembers. Source: `100` in `P_DamageMobj`.
const MAX_DAMAGE_COUNT: u8 = 100;
/// Level tics between hits from a damaging floor. Source: `leveltime & 0x1f`.
const SECTOR_DAMAGE_TICS: u32 = 32;
/// Damage that god mode and invulnerability cannot stop. Source:
/// `P_DamageMobj`.
const UNBLOCKABLE_DAMAGE: u16 = 1000;

impl PlayerBody {
    /// Applies damage after invulnerability and armor. Returns health lost.
    pub fn apply_damage(&mut self, amount: u16) -> u16 {
        self.apply_damage_from(amount, None)
    }

    /// Applies damage from a monster standing at `attacker`, or from none.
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
        if amount < UNBLOCKABLE_DAMAGE
            && (self.inventory.god_mode
                || self.inventory.powers.invulnerability_tics > 0)
        {
            return 0;
        }
        self.attacker = attacker;
        let (lost, taken) = self.inventory.apply_damage(amount);
        let count = u16::from(self.damage_count).saturating_add(taken);
        self.damage_count =
            u8::try_from(count.min(MAX_DAMAGE_COUNT.into())).unwrap_or(0);
        lost
    }

    /// Applies the special of the sector a live player stands on for one
    /// world tic: a secret found, damage every 32 tics of level time, and on
    /// an exit sector god mode off and an exit once health is 10 or less.
    /// Returns whether to exit. Source: `P_PlayerInSpecialSector`.
    pub(crate) fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool {
        if !self.is_alive() {
            return false;
        }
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
        let damage = sector.and_then(|sector| {
            (self.grounded && self.feet_z <= sector.floor_height)
                .then_some(sector.special.damage)
                .flatten()
        });
        let Some(damage) = damage else { return false };
        if damage.ends_level {
            self.inventory.god_mode = false;
        }
        if level.level_tics().is_multiple_of(SECTOR_DAMAGE_TICS) {
            self.apply_sector_damage(SectorDamage {
                amount: level.player_damage(damage.amount),
                ..damage
            });
        }
        damage.ends_level && self.is_alive() && self.inventory.health <= 10
    }

    pub(crate) fn apply_sector_damage(&mut self, damage: SectorDamage) -> u16 {
        if self.inventory.powers.radiation_suit_tics > 0 {
            match damage.suit {
                SuitProtection::Full => return 0,
                SuitProtection::Partial => {
                    self.partial_suit_damage_count =
                        self.partial_suit_damage_count.wrapping_add(1);
                    // Doom's P_Random() < 5 leak is about one hit in 51.
                    // Use a repeatable approximation until gameplay has a
                    // shared random stream.
                    if !self.partial_suit_damage_count.is_multiple_of(51) {
                        return 0;
                    }
                }
                SuitProtection::None => {}
            }
        }
        self.apply_damage(damage.amount)
    }
}
