use redlink_definitions::actors::StateLabel;

use super::super::inventory::PlayerInventory;
use super::{PlayerWeapon, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack};
use crate::AmmoType;
use crate::level::SkillLevel;
use crate::player::inventory::WeaponType;
use crate::things::DoomPickupKind;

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
                .map(|WeaponAttack::GunShots { accurate, .. }| (tic, accurate))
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

fn give(inventory: &mut PlayerInventory, pickup: DoomPickupKind) {
    inventory.apply_pickup(pickup, SkillLevel::Medium, false);
}

/// Ticks until the weapon is ready, returning the tics taken.
fn tics_until_ready(
    weapon: &mut PlayerWeapon,
    inventory: &mut PlayerInventory,
) -> u32 {
    for tic in 1..=100 {
        weapon.tic(false, true, inventory);
        if weapon.state().label() == StateLabel::Ready {
            return tic;
        }
    }
    panic!("the weapon never got ready");
}

fn sprite(weapon: &PlayerWeapon) -> &'static str {
    weapon.state().sprite_frame().unwrap().0
}

#[test]
fn a_new_weapon_picked_up_is_lowered_to_and_raised() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Shotgun));
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
    assert_eq!(tics_until_ready(&mut weapon, &mut inventory), 31);
    assert_eq!(sprite(&weapon), "SHTG");
    assert_eq!(inventory.ready_weapon(), WeaponType::Shotgun);
    assert_eq!(inventory.pending_weapon(), None);
}

#[test]
fn number_keys_change_to_owned_weapons_only() {
    let (mut weapon, mut inventory) = raised();
    inventory.select_slot(4);
    assert_eq!(inventory.pending_weapon(), None);
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Chaingun));
    tics_until_ready(&mut weapon, &mut inventory);
    inventory.select_slot(2);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PISG");
    inventory.select_slot(2);
    assert_eq!(inventory.pending_weapon(), None);
    inventory.select_slot(4);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "CHGG");
}

#[test]
fn the_shotgun_fires_seven_pellets_every_37_tics_with_a_two_step_flash() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    let mut fired = Vec::new();
    let mut lights = Vec::new();
    for tic in 1..=80 {
        if let Some(attack) = weapon.tic(true, true, &mut inventory) {
            fired.push((tic, attack));
        }
        lights.push(weapon.extra_light());
    }
    let blast = WeaponAttack::GunShots { count: 7, accurate: false };
    assert_eq!(fired, [(4, blast), (41, blast), (78, blast)]);
    assert_eq!(lights.get(3..10), Some(&[1, 1, 1, 2, 2, 2, 0][..]));
    assert_eq!(inventory.ammo(AmmoType::Shells), 8 - 3);
}

#[test]
fn the_chaingun_fires_every_four_tics_flashing_its_firing_frame() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Chaingun));
    tics_until_ready(&mut weapon, &mut inventory);
    let mut fired = Vec::new();
    for tic in 1..=16 {
        if weapon.tic(true, true, &mut inventory).is_some() {
            let flash = weapon.flash().unwrap().sprite_frame().unwrap();
            fired.push((tic, flash.1));
        }
    }
    assert_eq!(fired, [(1, 'A'), (5, 'B'), (9, 'A'), (13, 'B')]);
}

#[test]
fn an_empty_weapon_changes_to_the_best_one_with_ammo() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    inventory.select_slot(2);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PISG");
    inventory.use_ammo(AmmoType::Bullets, 100);
    weapon.tic(true, true, &mut inventory);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "SHTG");
}

#[test]
fn ammo_for_an_owned_weapon_after_none_changes_from_the_pistol() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    inventory.select_slot(2);
    tics_until_ready(&mut weapon, &mut inventory);
    inventory.use_ammo(AmmoType::Shells, 8);
    give(&mut inventory, DoomPickupKind::Shells);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
}
