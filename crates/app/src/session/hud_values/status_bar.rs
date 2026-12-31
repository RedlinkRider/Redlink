//! What the status bars of a WAD can show of the game.

use redlink_engine::{PlayerBody, RuntimeLevel};
use redlink_ui::{StatusBarAmmo, StatusBarValues, StatusBarWeapon};

/// What the status bars of a WAD can show of `player` on `level`.
pub(crate) fn status_bar_values(
    level: &RuntimeLevel,
    player: &PlayerBody,
    automap_open: bool,
) -> StatusBarValues {
    let game = level.definitions();
    let inventory = player.inventory();
    // Numbers in patches are the same 32 bits with and without a sign.
    let weapon_number =
        |weapon| game.weapon_number(weapon).map_or(-1, u32::cast_signed);
    let ammo_number = |kind| game.ammo_number(kind).map(u32::cast_signed);
    StatusBarValues {
        health: inventory.health().into(),
        armor: inventory.armor().into(),
        full_armor: i32::from(inventory.armor_class().max(1)) * 100,
        weapons: game
            .weapon_types()
            .map(|weapon| StatusBarWeapon {
                number: weapon_number(weapon),
                owned: inventory.owns_weapon(weapon),
                slot: game.weapon(weapon).choice.slot,
                ammo: game.weapon(weapon).ammo_type.and_then(ammo_number),
            })
            .collect(),
        ready_weapon: weapon_number(inventory.ready_weapon()),
        ammo: game
            .ammo_types()
            .filter_map(|kind| {
                Some(StatusBarAmmo {
                    number: ammo_number(kind)?,
                    held: inventory.ammo(kind).into(),
                    most: inventory.max_ammo(kind).into(),
                })
            })
            .collect(),
        automap_open,
        ..StatusBarValues::default()
    }
}

#[cfg(test)]
mod tests;
