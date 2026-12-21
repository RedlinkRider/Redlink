//! What the HUD shows of the player, as the plain values it draws.

use redlink_engine::{
    AmmoType, KeyColor, KeyItem, KeyLock, PlayerBody, WeaponType,
};
use std::f64::consts::{PI, TAU};

use redlink_ui::{FaceInput, HudAmmo, HudKey, HudValues};

/// The ammo types in both HUDs' order.
const AMMO: [AmmoType; 4] =
    [AmmoType::Bullets, AmmoType::Shells, AmmoType::Cells, AmmoType::Rockets];
/// The weapons the arms panel's numbers 2 to 7 light up for. Classic Doom
/// lights 3 for the shotgun only, not the super shotgun.
const ARMS: [WeaponType; 6] = [
    WeaponType::Pistol,
    WeaponType::Shotgun,
    WeaponType::Chaingun,
    WeaponType::RocketLauncher,
    WeaponType::PlasmaRifle,
    WeaponType::Bfg9000,
];

/// What the HUD shows of `player`.
pub(crate) fn hud_values(player: &PlayerBody) -> HudValues {
    let inventory = player.inventory();
    HudValues {
        health: inventory.health(),
        armor: inventory.armor(),
        ammo: AMMO.map(|kind| HudAmmo {
            held: inventory.ammo(kind),
            most: inventory.max_ammo(kind),
        }),
        ready_ammo: inventory
            .ready_weapon()
            .ammo_type()
            .map(|kind| inventory.ammo(kind)),
        arms: ARMS.map(|weapon| inventory.owns_weapon(weapon)),
        keys: [KeyColor::Blue, KeyColor::Yellow, KeyColor::Red]
            .map(|color| held_key(player, color)),
    }
}

/// The key of a color the player holds, the skull before the card.
fn held_key(player: &PlayerBody, color: KeyColor) -> Option<HudKey> {
    [(KeyItem::Skull, HudKey::Skull), (KeyItem::Card, HudKey::Card)]
        .into_iter()
        .find(|&(item, _)| player.has_keys_for(KeyLock::Color { color, item }))
        .map(|(_, key)| key)
}

/// What the status bar face reacts to this tic.
pub(crate) fn face_input(player: &PlayerBody) -> FaceInput {
    let inventory = player.inventory();
    let position = player.position();
    let attacker_angle = player.attacker().map(|attacker| {
        let toward = (attacker.y - position.y).atan2(attacker.x - position.x);
        let turn = (toward - player.yaw_radians()).rem_euclid(TAU);
        if turn > PI { turn - TAU } else { turn }
    });
    let weapons = WeaponType::ALL
        .into_iter()
        .enumerate()
        .filter(|&(_, weapon)| inventory.owns_weapon(weapon))
        .fold(0, |weapons, (bit, _)| weapons | 1 << bit);
    FaceInput {
        health: inventory.health(),
        damage_count: player.damage_count(),
        attacker_angle,
        invulnerable: inventory.god_mode()
            || inventory.powers().invulnerability_tics() > 0,
        attack_held: player.attack_held(),
        weapons,
    }
}

#[cfg(test)]
mod recorded;
