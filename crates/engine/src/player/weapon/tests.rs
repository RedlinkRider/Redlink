use redlink_definitions::actors::StateLabel;

use super::super::inventory::PlayerInventory;
use super::{PlayerWeapon, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack};
use crate::AmmoType;

fn raised() -> (PlayerWeapon, PlayerInventory) {
    let mut weapon = PlayerWeapon::pistol().unwrap();
    let mut inventory = PlayerInventory::new();
    for _ in 0..16 {
        assert_eq!(weapon.tic(false, true, &mut inventory), None);
    }
    (weapon, inventory)
}

/// Tics, counted from 1, on which the weapon fired, and whether each shot
/// was accurate.
fn shots(
    weapon: &mut PlayerWeapon,
    inventory: &mut PlayerInventory,
    attack: impl Fn(u32) -> bool,
    tics: u32,
) -> Vec<(u32, bool)> {
    (1..=tics)
        .filter_map(|tic| {
            weapon
                .tic(attack(tic), true, inventory)
                .map(|WeaponAttack::Pistol { accurate }| (tic, accurate))
        })
        .collect()
}

#[test]
fn the_pistol_raises_from_the_bottom_in_sixteen_tics() {
    let mut weapon = PlayerWeapon::pistol().unwrap();
    let mut inventory = PlayerInventory::new();
    assert_eq!(weapon.offset_y(), WEAPON_BOTTOM);
    for _ in 0..15 {
        weapon.tic(false, true, &mut inventory);
    }
    assert_eq!(weapon.state().label(), StateLabel::Select);
    assert_eq!(weapon.offset_y(), WEAPON_TOP + 6.0);
    weapon.tic(false, true, &mut inventory);
    assert_eq!(weapon.state().label(), StateLabel::Ready);
    assert_eq!(weapon.offset_y(), WEAPON_TOP);
}

#[test]
fn holding_attack_fires_every_nineteen_tics_after_an_accurate_first_shot() {
    let (mut weapon, mut inventory) = raised();
    let fired = shots(&mut weapon, &mut inventory, |_| true, 40);
    assert_eq!(fired, [(5, true), (19, false), (33, false)]);
    assert_eq!(inventory.ammo(AmmoType::Bullets), 47);
}

#[test]
fn firing_shows_a_bright_flash_that_lights_the_view_for_seven_tics() {
    let (mut weapon, mut inventory) = raised();
    shots(&mut weapon, &mut inventory, |tic| tic == 1, 5);
    let flash = weapon.flash().unwrap();
    assert_eq!(flash.sprite_frame(), Some(("PISF", 'A')));
    assert!(flash.is_bright());
    assert_eq!(weapon.extra_light(), 1);
    shots(&mut weapon, &mut inventory, |_| false, 5);
    assert!(weapon.flash().is_some());
    shots(&mut weapon, &mut inventory, |_| false, 1);
    assert_eq!(weapon.flash(), None);
    assert_eq!(weapon.extra_light(), 0);
}

#[test]
fn releasing_attack_returns_to_ready_and_the_next_shot_is_accurate() {
    let (mut weapon, mut inventory) = raised();
    let fired = shots(&mut weapon, &mut inventory, |tic| tic <= 5, 30);
    assert_eq!(fired, [(5, true)]);
    assert_eq!(weapon.state().label(), StateLabel::Ready);
    let fired = shots(&mut weapon, &mut inventory, |_| true, 5);
    assert_eq!(fired, [(5, true)]);
}

#[test]
fn the_pistol_does_not_fire_without_bullets() {
    let (mut weapon, mut inventory) = raised();
    inventory.use_ammo(AmmoType::Bullets, 50);
    assert!(shots(&mut weapon, &mut inventory, |_| true, 40).is_empty());
    assert_eq!(weapon.state().label(), StateLabel::Ready);
}

#[test]
fn a_dead_player_lowers_the_weapon_out_of_view_and_keeps_it_there() {
    let (mut weapon, mut inventory) = raised();
    for _ in 0..40 {
        assert_eq!(weapon.tic(true, false, &mut inventory), None);
    }
    assert_eq!(weapon.state().label(), StateLabel::Deselect);
    assert_eq!(weapon.offset_y(), WEAPON_BOTTOM);
}
