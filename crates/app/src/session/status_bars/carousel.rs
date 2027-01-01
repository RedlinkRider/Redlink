//! When the weapons pass by in a status bar, and where they are.

use redlink_definitions::GameDefinitions;
use redlink_definitions::actors::WeaponType;
use redlink_engine::PlayerInventory;
use redlink_ui::{StatusBarCarousel, StatusBarIcon};

/// Tics that the weapons still show once the new one is chosen.
const STAYS: f32 = 17.0;
/// Tics in which the new weapon moves to the middle.
const SLIDES: f32 = 35.0 / 8.0;
/// How many places they move at most.
const FARTHEST: f32 = 2.0;

/// Follows which weapon the player changes to.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct WeaponChange {
    /// The weapon in hand, or the one it is making room for.
    chosen: Option<WeaponType>,
    /// The level time of the last change, and how many places it moved by.
    last: Option<(f32, f32)>,
    /// The level time at which the weapons are gone.
    ends: f32,
}

impl WeaponChange {
    /// The weapons that pass by at the level time `now`, which are none unless
    /// the player just changed weapons. `hidden` ends it early.
    pub(super) fn carousel(
        &mut self,
        game: &GameDefinitions,
        inventory: PlayerInventory,
        now: f32,
        hidden: bool,
    ) -> StatusBarCarousel {
        let pending = inventory.pending_weapon();
        let chosen = pending.unwrap_or_else(|| inventory.ready_weapon());
        let before = self.chosen.replace(chosen);
        let changed = before.is_some_and(|before| before != chosen);
        let started = self.last.is_some_and(|(start, _)| start <= now);
        if hidden || !changed && (!started || now >= self.ends) {
            self.last = None;
            return StatusBarCarousel::default();
        }
        let mut weapons: Vec<_> = game
            .weapon_types()
            .filter(|&weapon| inventory.owns_weapon(weapon))
            .collect();
        weapons.sort_by_key(|&weapon| {
            let choice = game.weapon(weapon).choice;
            (choice.slot, choice.slot_priority)
        });
        let place = |weapon| weapons.iter().position(|&it| it == weapon);
        let middle = place(chosen).unwrap_or_default();
        if changed {
            let from = before.and_then(place).unwrap_or(middle);
            let places = middle as f32 - from as f32;
            self.last = Some((now, places.clamp(-FARTHEST, FARTHEST)));
        }
        if changed || pending.is_some() {
            self.ends = now + STAYS;
        }
        let away = self.last.map_or(0.0, |(start, places)| {
            let left = (1.0 - (now - start) / SLIDES).max(0.0);
            places * left * left
        });
        let icons = weapons.iter().map(|&weapon| {
            let icon = game.weapon(weapon).choice.icon;
            let number = game.weapon_number(weapon);
            let held = game.held_picture(weapon);
            number
                .map(|it| StatusBarIcon::new(it, icon, held))
                .unwrap_or_default()
        });
        StatusBarCarousel { weapons: icons.collect(), chosen: middle, away }
    }
}

#[cfg(test)]
mod tests;
