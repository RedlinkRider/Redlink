//! What touching the items of a map gives.

use crate::specials::{KeyColor, KeyItem};
use redlink_definitions::actors::{Id24Flag, WeaponType};
use redlink_definitions::{ActorDefinition, GameDefinitions, ItemPickup};

/// A classic pickup with an implemented inventory effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomPickupKind {
    /// A pickup that adds health up to the bonus limit.
    HealthBonus,
    /// A pickup that adds armor up to the bonus limit.
    ArmorBonus,
    /// A small health pickup.
    Stimpack,
    /// A health kit pickup.
    Medikit,
    /// A soul sphere that grants bonus health.
    SoulSphere,
    /// Green armor pickup.
    GreenArmor,
    /// Blue armor pickup.
    BlueArmor,
    /// A small bullet ammunition pickup.
    BulletClip,
    /// A box of bullet ammunition.
    BulletBox,
    /// A shell ammunition pickup.
    Shells,
    /// A box of shell ammunition.
    ShellBox,
    /// A rocket ammunition pickup.
    Rocket,
    /// A box of rocket ammunition.
    RocketBox,
    /// An energy cell pickup.
    EnergyCell,
    /// A pack of energy cells.
    EnergyCellPack,
    /// A backpack that expands ammunition capacity.
    Backpack,
    /// A pickup granting temporary invulnerability.
    Invulnerability,
    /// A berserk pickup that restores health and grants the fist power.
    Berserk,
    /// A pickup granting temporary partial invisibility.
    Invisibility,
    /// A pickup granting temporary radiation protection.
    RadiationSuit,
    /// A computer map pickup.
    ComputerMap,
    /// A pickup granting temporary light amplification.
    LightAmplification,
    /// A mega sphere pickup.
    MegaSphere,
    /// A weapon pickup, identified by its weapon type.
    Weapon(WeaponType),
}

/// The sprite of the item that an editor number places, by which the original
/// tells items apart. Source: `P_TouchSpecialThing`.
fn item_sprite(game: &GameDefinitions, type_id: u16) -> Option<&'static str> {
    let item =
        game.static_thing(type_id).filter(|thing| thing.flags.special)?;
    GameDefinitions::original_sprite(game.state(item.states.spawn)?.sprite)
}

/// What touching the item of an editor number in `game` gives; `None` for keys and for
/// what is no item.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_engine::{DoomPickupKind, doom_pickup_kind};
///
/// let game = GameDefinitions::builtin();
/// assert_eq!(doom_pickup_kind(game, 2011), Some(DoomPickupKind::Stimpack));
/// // An imp.
/// assert_eq!(doom_pickup_kind(game, 3001), None);
/// ```
#[must_use]
pub fn doom_pickup_kind(
    game: &GameDefinitions,
    type_id: u16,
) -> Option<DoomPickupKind> {
    pickup_of_sprite(item_sprite(game, type_id)?)
}

/// What touching an item that shows `sprite`, by its original name, gives.
fn pickup_of_sprite(sprite: &str) -> Option<DoomPickupKind> {
    Some(match sprite {
        "ARM1" => DoomPickupKind::GreenArmor,
        "ARM2" => DoomPickupKind::BlueArmor,
        "BON1" => DoomPickupKind::HealthBonus,
        "BON2" => DoomPickupKind::ArmorBonus,
        "SOUL" => DoomPickupKind::SoulSphere,
        "MEGA" => DoomPickupKind::MegaSphere,
        "STIM" => DoomPickupKind::Stimpack,
        "MEDI" => DoomPickupKind::Medikit,
        "PINV" => DoomPickupKind::Invulnerability,
        "PSTR" => DoomPickupKind::Berserk,
        "PINS" => DoomPickupKind::Invisibility,
        "SUIT" => DoomPickupKind::RadiationSuit,
        "PMAP" => DoomPickupKind::ComputerMap,
        "PVIS" => DoomPickupKind::LightAmplification,
        "CLIP" => DoomPickupKind::BulletClip,
        "AMMO" => DoomPickupKind::BulletBox,
        "ROCK" => DoomPickupKind::Rocket,
        "BROK" => DoomPickupKind::RocketBox,
        "CELL" => DoomPickupKind::EnergyCell,
        "CELP" => DoomPickupKind::EnergyCellPack,
        "SHEL" => DoomPickupKind::Shells,
        "SBOX" => DoomPickupKind::ShellBox,
        "BPAK" => DoomPickupKind::Backpack,
        "BFUG" => DoomPickupKind::Weapon(WeaponType::Bfg9000),
        "MGUN" => DoomPickupKind::Weapon(WeaponType::Chaingun),
        "CSAW" => DoomPickupKind::Weapon(WeaponType::Chainsaw),
        "LAUN" => DoomPickupKind::Weapon(WeaponType::RocketLauncher),
        "PLAS" => DoomPickupKind::Weapon(WeaponType::PlasmaRifle),
        "SHOT" => DoomPickupKind::Weapon(WeaponType::Shotgun),
        "SGN2" => DoomPickupKind::Weapon(WeaponType::SuperShotgun),
        _ => return None,
    })
}

/// An item as the player touches it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TouchedItem {
    /// What it gives by its sprite.
    pub(crate) by_sprite: DoomPickupKind,
    pub(crate) fields: ItemPickup,
    /// Whether it lies there for good.
    pub(crate) stays: bool,
}

impl TouchedItem {
    /// `sprite` is the original name of what the item shows now. `None` if it
    /// is a key or nothing to pick up.
    pub(crate) fn new(
        thing: &ActorDefinition,
        sprite: Option<&str>,
    ) -> Option<Self> {
        Some(Self {
            by_sprite: pickup_of_sprite(sprite?)?,
            fields: thing.pickup,
            stays: thing.flags.id24.has(Id24Flag::StaysInSinglePlayer),
        })
    }
}

/// The key that an editor number places. Source: `P_TouchSpecialThing`.
pub(crate) fn key_kind(
    game: &GameDefinitions,
    type_id: u16,
) -> Option<(KeyColor, KeyItem)> {
    Some(match item_sprite(game, type_id)? {
        "BKEY" => (KeyColor::Blue, KeyItem::Card),
        "YKEY" => (KeyColor::Yellow, KeyItem::Card),
        "RKEY" => (KeyColor::Red, KeyItem::Card),
        "BSKU" => (KeyColor::Blue, KeyItem::Skull),
        "YSKU" => (KeyColor::Yellow, KeyItem::Skull),
        "RSKU" => (KeyColor::Red, KeyItem::Skull),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
