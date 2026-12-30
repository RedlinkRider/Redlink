//! Which weapon a number key or the end of the ammunition brings up.

use std::cmp::Reverse;

use redlink_definitions::actors::{AmmoType, WeaponType};

use super::PlayerInventory;
use crate::player::keys::PlayerKeys;
use crate::things::{DoomPickupKind, Gift, gift_of_item};

impl PlayerInventory {
    /// Changes to the weapon of number key `slot` that comes after the one in
    /// hand, or else to the first of them. Source: the ID24 specification; its
    /// numbers for the original's weapons make this the change in
    /// `P_PlayerThink`.
    ///
    /// `always_allow_fists` lets the fist be chosen whatever its rules say.
    pub(in crate::player) fn select_slot(
        &mut self,
        slot: u8,
        always_allow_fists: bool,
        keys: PlayerKeys,
    ) {
        let choice = |weapon| self.game.0.weapon(weapon).choice;
        let mut weapons: Vec<_> = self
            .game
            .0
            .weapon_types()
            .filter(|&weapon| choice(weapon).slot == i32::from(slot))
            .filter(|&weapon| {
                self.may_choose(weapon, keys)
                    || always_allow_fists
                        && weapon == WeaponType::Fist
                        && self.can_select(weapon)
            })
            .collect();
        weapons.sort_by_key(|&weapon| Reverse(choice(weapon).slot_priority));
        let ready = weapons.iter().position(|&it| it == self.ready_weapon);
        let next = ready.and_then(|index| weapons.get(index + 1));
        if let Some(&weapon) = next.or(weapons.first())
            && weapon != self.ready_weapon
        {
            self.change_weapon(weapon);
        }
    }

    /// The weapon classic `P_CheckAmmo` changes to when the one in hand is
    /// out of ammo, best first.
    pub(in crate::player) fn change_for_ammo(&mut self, keys: PlayerKeys) {
        let game = self.game.0;
        let best = game
            .weapon_types()
            .filter(|&weapon| self.may_choose(weapon, keys))
            .filter(|&weapon| {
                let (kind, needed) = self.ammo_to_change_to(weapon);
                kind.is_none_or(|kind| self.ammo(kind) >= needed)
            })
            .min_by_key(|&it| Reverse(game.weapon(it).choice.switch_priority));
        if best.is_some() {
            self.pending_weapon = best;
        }
    }

    /// The ammunition that lets an empty weapon change to `weapon`. The
    /// original asks for these kinds, whatever a patch lets the weapons use,
    /// unless it also says how much they use per shot.
    fn ammo_to_change_to(self, weapon: WeaponType) -> (Option<AmmoType>, u16) {
        let own = self.game.0.weapon(weapon);
        if own.ammo_per_shot.is_some() {
            return (own.ammo_type, own.ammo_needed());
        }
        match weapon {
            WeaponType::Fist | WeaponType::Chainsaw => (None, 0),
            WeaponType::Pistol | WeaponType::Chaingun => {
                (Some(AmmoType::Bullets), 1)
            }
            WeaponType::Shotgun => (Some(AmmoType::Shells), 1),
            // QUIRK: One more than a shot of these two takes.
            WeaponType::SuperShotgun => (Some(AmmoType::Shells), 3),
            WeaponType::Bfg9000 => (Some(AmmoType::Cells), 41),
            WeaponType::RocketLauncher => (Some(AmmoType::Rockets), 1),
            WeaponType::PlasmaRifle => (Some(AmmoType::Cells), 1),
            WeaponType::Incinerator
            | WeaponType::CalamityBlade
            | WeaponType::Added(_) => (own.ammo_type, own.ammo_needed()),
        }
    }

    /// Whether the player has `weapon` and its own rules let it be chosen.
    fn may_choose(self, weapon: WeaponType, keys: PlayerKeys) -> bool {
        let owns_weapon = |number| {
            let weapon = self.game.0.weapon_numbered(number);
            weapon.is_some_and(|it| self.can_select(it))
        };
        self.can_select(weapon)
            && self
                .game
                .0
                .weapon(weapon)
                .choice
                .allows(owns_weapon, |number| self.owns_item(number, keys))
    }

    /// Whether the player has the item with this number of ID24's `Pickup item
    /// type`, among those that can be kept.
    fn owns_item(self, number: u32, keys: PlayerKeys) -> bool {
        let powers = self.powers;
        let misc = self.game.0.misc();
        match gift_of_item(number) {
            Some(Gift::Key(color, item)) => keys.has(color, item),
            Some(Gift::Item(item)) => match item {
                DoomPickupKind::Backpack => self.backpack,
                DoomPickupKind::GreenArmor => {
                    self.armor_class == misc.green_armor_class
                }
                DoomPickupKind::BlueArmor => {
                    self.armor_class == misc.blue_armor_class
                }
                DoomPickupKind::ComputerMap => powers.computer_map,
                DoomPickupKind::Berserk => powers.berserk(),
                DoomPickupKind::LightAmplification => {
                    powers.light_amplification_tics > 0
                }
                DoomPickupKind::Invisibility => powers.invisibility_tics > 0,
                DoomPickupKind::RadiationSuit => powers.radiation_suit_tics > 0,
                DoomPickupKind::Invulnerability => {
                    powers.invulnerability_tics > 0
                }
                _ => false,
            },
            _ => false,
        }
    }
}
