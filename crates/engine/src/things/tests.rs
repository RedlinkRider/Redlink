use super::DoomPickupKind;
use crate::specials::{KeyColor, KeyItem};
use redlink_definitions::actors::WeaponType;
use redlink_definitions::{ActorDefinition, GameDefinitions};

fn static_thing(number: u16) -> Option<&'static ActorDefinition> {
    GameDefinitions::builtin().static_thing(number)
}

fn doom_pickup_kind(number: u16) -> Option<DoomPickupKind> {
    super::doom_pickup_kind(GameDefinitions::builtin(), number)
}

fn key_kind(number: u16) -> Option<(KeyColor, KeyItem)> {
    super::key_kind(GameDefinitions::builtin(), number)
}

#[test]
fn items_and_decorations_say_what_blocks_and_hangs() {
    let flags = |number| {
        let flags = static_thing(number).unwrap().flags;
        (flags.special, flags.solid, flags.spawn_ceiling)
    };
    // A pillar, a health bonus, a candle, a hanging victim and gibs.
    assert_eq!(flags(48), (false, true, false));
    assert_eq!(flags(2014), (true, false, false));
    assert_eq!(flags(34), (false, false, false));
    assert_eq!(flags(73), (false, true, true));
    assert_eq!(flags(79), (false, false, false));
    let tree = static_thing(54).unwrap();
    assert_eq!((tree.radius, tree.height), (32.0, 16.0));
    // A barrel is an actor.
    assert!(static_thing(2035).is_none());
}

#[test]
fn basic_nonweapon_pickups_keep_their_universal_effect_kind() {
    assert_eq!(doom_pickup_kind(2011), Some(DoomPickupKind::Stimpack));
    assert_eq!(doom_pickup_kind(2019), Some(DoomPickupKind::BlueArmor));
    assert_eq!(doom_pickup_kind(2022), Some(DoomPickupKind::Invulnerability));
    assert_eq!(doom_pickup_kind(2023), Some(DoomPickupKind::Berserk));
    assert_eq!(doom_pickup_kind(2024), Some(DoomPickupKind::Invisibility));
    assert_eq!(doom_pickup_kind(2025), Some(DoomPickupKind::RadiationSuit));
    assert_eq!(doom_pickup_kind(2026), Some(DoomPickupKind::ComputerMap));
    assert_eq!(doom_pickup_kind(2046), Some(DoomPickupKind::RocketBox));
    assert_eq!(
        doom_pickup_kind(2045),
        Some(DoomPickupKind::LightAmplification)
    );
    assert_eq!(doom_pickup_kind(2049), Some(DoomPickupKind::ShellBox));
    assert_eq!(doom_pickup_kind(83), Some(DoomPickupKind::MegaSphere));
    assert_eq!(doom_pickup_kind(3001), None);
}

#[test]
fn weapon_pickups_give_their_weapon() {
    for (editor_number, weapon) in [
        (82, WeaponType::SuperShotgun),
        (2001, WeaponType::Shotgun),
        (2002, WeaponType::Chaingun),
        (2003, WeaponType::RocketLauncher),
        (2004, WeaponType::PlasmaRifle),
        (2005, WeaponType::Chainsaw),
        (2006, WeaponType::Bfg9000),
    ] {
        assert_eq!(
            doom_pickup_kind(editor_number),
            Some(DoomPickupKind::Weapon(weapon))
        );
    }
}

#[test]
fn every_item_gives_something() {
    // MBF's sceptre and bible give something in its beta emulation alone.
    const NO_USE: [u16; 2] = [2016, 2017];
    let items = (0..=5000).filter(|number| !NO_USE.contains(number));
    let items = items.filter(|&number| {
        static_thing(number).is_some_and(|thing| thing.flags.special)
    });
    for number in items {
        assert_ne!(
            doom_pickup_kind(number).is_some(),
            key_kind(number).is_some(),
            "{number}"
        );
    }
    assert_eq!(key_kind(5), Some((KeyColor::Blue, KeyItem::Card)));
    assert_eq!(key_kind(38), Some((KeyColor::Red, KeyItem::Skull)));
}
