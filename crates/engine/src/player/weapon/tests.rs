use redlink_definitions::actors::{
    ActionFunction, ActorClass, StateLabel, WeaponFlag, WeaponFlags,
};
use redlink_definitions::{
    AmmoDefinition, GameDefinitions, SoundEffect, State, StateId, WeaponChoice,
    WeaponDefinition,
};

use super::super::inventory::PlayerInventory;
use super::{
    PlayerWeapon, RAISE_SPEED, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack,
    WeaponInput,
};
use crate::AmmoType;
use crate::level::SkillLevel;
use crate::player::inventory::WeaponType;
use crate::player::keys::PlayerKeys;
use crate::random::GameplayRandom;
use crate::specials::{KeyColor, KeyItem};
use crate::things::DoomPickupKind;

/// Presses number key `slot`, without any key cards.
fn select_slot(inventory: &mut PlayerInventory, slot: u8, fists: bool) {
    inventory.select_slot(slot, fists, PlayerKeys::default());
}

fn step(
    weapon: &mut PlayerWeapon,
    attack: bool,
    alive: bool,
    inventory: &mut PlayerInventory,
) -> Option<WeaponAttack> {
    let mut input = WeaponInput {
        attack,
        alive,
        bob: 0.0,
        level_tics: 0,
        inventory,
        keys: PlayerKeys::default(),
        random: &mut GameplayRandom::new_game(),
        attacks: Vec::new(),
    };
    weapon.tic(&mut input);
    assert!(input.attacks.len() <= 1, "only a patch fires more");
    input.attacks.pop()
}

fn raised() -> (PlayerWeapon, PlayerInventory) {
    let mut weapon = PlayerWeapon::pistol().unwrap();
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    for _ in 0..16 {
        assert_eq!(step(&mut weapon, false, true, &mut inventory), None);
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
        .filter_map(|tic| match step(weapon, attack(tic), true, inventory)? {
            WeaponAttack::GunShots { accurate, .. } => Some((tic, accurate)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_pistol_raises_from_the_bottom_in_sixteen_tics() {
    let mut weapon = PlayerWeapon::pistol().unwrap();
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    assert_eq!(weapon.offset_y(), WEAPON_BOTTOM);
    for _ in 0..15 {
        step(&mut weapon, false, true, &mut inventory);
    }
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Select);
    assert_eq!(weapon.offset_y(), WEAPON_TOP + 6.0);
    step(&mut weapon, false, true, &mut inventory);
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Ready);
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
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Ready);
    let fired = shots(&mut weapon, &mut inventory, |_| true, 5);
    assert_eq!(fired, [(5, true)]);
}

/// The pistol, whose first firing state goes on through twelve states without
/// tics to the one that fires, or back to the first of them.
fn pistol_with_a_detour(back: bool) -> PlayerWeapon {
    let mut game = GameDefinitions::builtin().clone();
    let fire = GameDefinitions::builtin()
        .first_state(ActorClass::Pistol, StateLabel::Fire)
        .unwrap();
    let first = *game.state(fire).unwrap();
    let detour = 100..112;
    for id in detour.clone() {
        let next = match id + 1 {
            next if detour.contains(&next) => StateId(next),
            _ if back => StateId(detour.start),
            _ => first.next,
        };
        let state = State { tics: 0, action: None, next, ..first };
        game.replace_state(StateId(id), state);
    }
    let next = StateId(detour.start);
    game.replace_state(fire, State { next, ..first });
    let game = Box::leak(Box::new(game));
    PlayerWeapon::bring_up(
        game,
        &mut PlayerInventory::new(GameDefinitions::builtin()),
    )
    .unwrap()
}

#[test]
fn a_weapon_passes_all_states_without_tics_in_one_tic() {
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    let mut weapon = pistol_with_a_detour(false);
    shots(&mut weapon, &mut inventory, |_| false, 16);
    let fired = shots(&mut weapon, &mut inventory, |_| true, 6);
    assert_eq!(fired, [(5, true)]);

    // States that only lead to each other end nowhere.
    let mut weapon = pistol_with_a_detour(true);
    shots(&mut weapon, &mut inventory, |_| false, 16);
    let fired = shots(&mut weapon, &mut inventory, |_| true, 40);
    assert_eq!(fired, []);
}

#[test]
fn the_pistol_does_not_fire_without_bullets() {
    let (mut weapon, mut inventory) = raised();
    inventory.use_ammo(AmmoType::Bullets, 50);
    assert!(shots(&mut weapon, &mut inventory, |_| true, 40).is_empty());
}

#[test]
fn a_dead_player_lowers_the_weapon_out_of_view_and_keeps_it_there() {
    let (mut weapon, mut inventory) = raised();
    for _ in 0..40 {
        assert_eq!(step(&mut weapon, true, false, &mut inventory), None);
    }
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Deselect);
    assert_eq!(weapon.offset_y(), WEAPON_BOTTOM);
}

#[test]
fn a_weapon_dropped_mid_shot_starts_lowering_on_the_next_tic() {
    let (mut weapon, mut inventory) = raised();
    step(&mut weapon, true, true, &mut inventory);
    assert_ne!(weapon.state().label().unwrap(), StateLabel::Deselect);
    let raised_offset = weapon.offset_y();
    step(&mut weapon, false, false, &mut inventory);
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Deselect);
    assert!(weapon.offset_y() > raised_offset);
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
        step(weapon, false, true, inventory);
        if weapon.state().label().unwrap() == StateLabel::Ready
            && inventory.pending_weapon().is_none()
        {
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
    select_slot(&mut inventory, 4, false);
    assert_eq!(inventory.pending_weapon(), None);
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Chaingun));
    tics_until_ready(&mut weapon, &mut inventory);
    select_slot(&mut inventory, 2, false);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PISG");
    select_slot(&mut inventory, 2, false);
    assert_eq!(inventory.pending_weapon(), None);
    select_slot(&mut inventory, 4, false);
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
        if let Some(attack) = step(&mut weapon, true, true, &mut inventory) {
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
        if step(&mut weapon, true, true, &mut inventory).is_some() {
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
    select_slot(&mut inventory, 2, false);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PISG");
    inventory.use_ammo(AmmoType::Bullets, 100);
    step(&mut weapon, true, true, &mut inventory);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "SHTG");
}

#[test]
fn ammo_for_an_owned_weapon_after_none_changes_from_the_pistol() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Shotgun));
    tics_until_ready(&mut weapon, &mut inventory);
    select_slot(&mut inventory, 2, false);
    tics_until_ready(&mut weapon, &mut inventory);
    inventory.use_ammo(AmmoType::Shells, 8);
    give(&mut inventory, DoomPickupKind::Shells);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
}

/// Tics, counted from 1, on which the ready `weapon` fired a missile while
/// attack was held.
fn missiles(
    weapon: &mut PlayerWeapon,
    inventory: &mut PlayerInventory,
    tics: u32,
) -> Vec<(u32, ActorClass)> {
    (1..=tics)
        .filter_map(|tic| match step(weapon, true, true, inventory)? {
            WeaponAttack::Missile { class } => Some((tic, class)),
            _ => None,
        })
        .collect()
}

fn ready_with(weapon_type: WeaponType) -> (PlayerWeapon, PlayerInventory) {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Weapon(weapon_type));
    tics_until_ready(&mut weapon, &mut inventory);
    (weapon, inventory)
}

#[test]
fn the_rocket_launcher_flashes_then_fires_a_rocket_every_20_tics() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::RocketLauncher);
    let mut lights = Vec::new();
    let mut fired = Vec::new();
    for tic in 1..=45 {
        if let Some(attack) = step(&mut weapon, tic <= 21, true, &mut inventory)
        {
            fired.push((tic, attack));
        }
        lights.push(weapon.extra_light());
    }
    let rocket = WeaponAttack::Missile { class: ActorClass::Rocket };
    assert_eq!(fired, [(9, rocket), (29, rocket)]);
    let expected = [1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 0];
    assert_eq!(lights.get(..15), Some(&expected[..]));
    assert_eq!(inventory.ammo(AmmoType::Rockets), 2 - 2);
}

#[test]
fn the_rocket_launcher_waits_for_a_new_press_after_a_change() {
    let (mut weapon, mut inventory) = raised();
    assert!(!shots(&mut weapon, &mut inventory, |_| true, 5).is_empty());
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::RocketLauncher));
    assert!(missiles(&mut weapon, &mut inventory, 80).is_empty());
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Ready);
    step(&mut weapon, false, true, &mut inventory);
    assert_eq!(missiles(&mut weapon, &mut inventory, 9).len(), 1);
}

#[test]
fn the_plasma_rifle_fires_every_three_tics_while_held() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::PlasmaRifle);
    let fired: Vec<_> = missiles(&mut weapon, &mut inventory, 10)
        .into_iter()
        .map(|(tic, _)| tic)
        .collect();
    assert_eq!(fired, [1, 4, 7, 10]);
}

#[test]
fn a_plasma_shot_shows_one_flash_frame_then_cools_down_for_20_tics() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::PlasmaRifle);
    let mut flashes = Vec::new();
    for tic in 1..=24 {
        step(&mut weapon, tic == 1, true, &mut inventory);
        flashes.push(weapon.flash().is_some());
    }
    assert_eq!(flashes.iter().filter(|&&shown| shown).count(), 3);
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Ready);
    assert_eq!(missiles(&mut weapon, &mut inventory, 1).len(), 1);
}

#[test]
fn the_bfg_fires_after_30_tics_using_40_cells() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::Bfg9000);
    let cells = inventory.ammo(AmmoType::Cells);
    assert!(step(&mut weapon, true, true, &mut inventory).is_none());
    assert_eq!(weapon.take_sound(), Some(SoundEffect::BfgWindup));
    let fired = missiles(&mut weapon, &mut inventory, 39);
    assert_eq!(fired, [(30, ActorClass::BfgBall)]);
    assert_eq!(inventory.ammo(AmmoType::Cells), cells - 40);
}

#[test]
fn a_chaingun_flash_ends_after_its_frame_when_the_second_bullet_is_missing() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::Chaingun);
    let bullets = inventory.ammo(AmmoType::Bullets);
    inventory.use_ammo(AmmoType::Bullets, bullets - 1);
    let mut shown = 0;
    for _ in 0..12 {
        step(&mut weapon, true, true, &mut inventory);
        shown += u32::from(weapon.flash().is_some());
    }
    assert_eq!(shown, 4);
}

/// Tics, counted from 1, on which the ready `weapon` attacked while attack
/// was held.
fn attack_tics(
    weapon: &mut PlayerWeapon,
    inventory: &mut PlayerInventory,
    tics: u32,
) -> Vec<u32> {
    (1..=tics)
        .filter(|_| step(weapon, true, true, inventory).is_some())
        .collect()
}

#[test]
fn the_super_shotgun_blasts_every_51_tics_using_two_shells() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::SuperShotgun);
    let shells = inventory.ammo(AmmoType::Shells);
    assert_eq!(attack_tics(&mut weapon, &mut inventory, 57), [4, 55]);
    assert_eq!(inventory.ammo(AmmoType::Shells), shells - 4);
    let flash = weapon.flash().map(|flash| flash.sprite_frame());
    assert_eq!(flash, Some(Some(("SHT2", 'I'))));
}

#[test]
fn super_shotgun_reload_plays_open_load_and_close_in_order() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::SuperShotgun);
    let mut sounds = Vec::new();
    for tic in 0..55 {
        step(&mut weapon, tic == 0, true, &mut inventory);
        sounds.extend(weapon.take_sound());
    }
    assert_eq!(
        sounds,
        [
            SoundEffect::SuperShotgunOpen,
            SoundEffect::SuperShotgunLoad,
            SoundEffect::SuperShotgunClose,
        ]
    );
}

#[test]
fn the_chainsaw_cuts_every_four_tics_without_ammo() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::Chainsaw);
    let bullets = inventory.ammo(AmmoType::Bullets);
    assert_eq!(attack_tics(&mut weapon, &mut inventory, 13), [4, 8, 12]);
    assert_eq!(inventory.ammo(AmmoType::Bullets), bullets);
    assert_eq!(weapon.flash(), None);
}

#[test]
fn the_fist_punches_every_17_tics_and_berserk_changes_to_it() {
    let (mut weapon, mut inventory) = raised();
    give(&mut inventory, DoomPickupKind::Berserk);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Fist));
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PUNG");
    assert_eq!(attack_tics(&mut weapon, &mut inventory, 30), [5, 22]);
}

#[test]
fn an_empty_pistol_changes_to_the_fist() {
    let (mut weapon, mut inventory) = raised();
    inventory.use_ammo(AmmoType::Bullets, 100);
    step(&mut weapon, true, true, &mut inventory);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Fist));
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(sprite(&weapon), "PUNG");
}

#[test]
fn all_weapons_gives_full_ammo_and_blue_armor() {
    let (_, mut inventory) = raised();
    inventory.give_all_weapons(false);
    let mut weapons = GameDefinitions::builtin().weapon_types();
    assert!(weapons.all(|weapon| inventory.owns_weapon(weapon)));
    assert!(!inventory.owns_weapon(WeaponType::Incinerator));
    assert_eq!(inventory.ammo(AmmoType::Cells), 300);
    assert_eq!((inventory.armor(), inventory.armor_class()), (200, 2));
}

#[test]
fn weapons_the_game_lacks_are_never_selected() {
    let (_, mut inventory) = raised();
    inventory.set_missing_weapons(&[
        WeaponType::PlasmaRifle,
        WeaponType::Bfg9000,
        WeaponType::SuperShotgun,
    ]);
    inventory.give_all_weapons(false);
    select_slot(&mut inventory, 6, false);
    assert_eq!(inventory.pending_weapon(), None);
    select_slot(&mut inventory, 3, false);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Shotgun));
    inventory.change_for_ammo(PlayerKeys::default());
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Chaingun));
}

#[test]
fn a_ready_weapon_sways_with_the_bob_and_is_drawn_between_tics() {
    let (mut weapon, mut inventory) = raised();
    let random = &mut GameplayRandom::new_game();
    let mut sway = |weapon: &mut PlayerWeapon, level_tics| {
        weapon.tic(&mut WeaponInput {
            attack: false,
            alive: true,
            bob: 16.0,
            level_tics,
            keys: PlayerKeys::default(),
            inventory: &mut inventory,
            random,
            attacks: Vec::new(),
        });
        weapon.offset(1.0)
    };
    let [x, y] = sway(&mut weapon, 0);
    assert!((x - 16.0).abs() < 1e-9 && (y - WEAPON_TOP).abs() < 1e-9);
    let [x, y] = sway(&mut weapon, 16);
    assert!(x.abs() < 1e-9 && (y - (WEAPON_TOP + 16.0)).abs() < 1e-9);
    let [x, y] = sway(&mut weapon, 48);
    assert!(x.abs() < 1e-9 && (y - (WEAPON_TOP + 16.0)).abs() < 1e-9);
    let [x, y] = weapon.offset(0.5);
    assert!(x.abs() < 1e-9 && (y - (WEAPON_TOP + 16.0)).abs() < 1e-9);
    sway(&mut weapon, 32);
    let [x, y] = weapon.offset(0.5);
    assert!((x + 8.0).abs() < 1e-9 && (y - (WEAPON_TOP + 8.0)).abs() < 1e-9);
    let [x, y] = weapon.offset_with_bob(0.5, 0.5);
    assert!((x + 4.0).abs() < 1e-9 && (y - (WEAPON_TOP + 4.0)).abs() < 1e-9);
    let [x, y] = weapon.offset_with_bob(0.5, 0.0);
    assert!(x.abs() < 1e-9 && (y - WEAPON_TOP).abs() < 1e-9);

    // A swayed weapon still goes all the way down, without a jump.
    sway(&mut weapon, 16);
    let mut last = WEAPON_TOP;
    while weapon.offset_y < WEAPON_BOTTOM {
        weapon.previous_offset = [weapon.offset_x, weapon.offset_y];
        weapon.previous_sway_y = weapon.sway_y;
        weapon.offset_y = (weapon.offset_y + RAISE_SPEED).min(WEAPON_BOTTOM);
        let [_, y] = weapon.offset_with_bob(1.0, 0.0);
        assert!(y > last && y - last < RAISE_SPEED * 1.5, "{last} {y}");
        last = y;
    }
    assert_eq!(last, WEAPON_BOTTOM);
}

#[test]
fn a_chaingun_refire_frame_without_bullets_still_plays_the_pistol_sound_once() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::Chaingun);
    let bullets = inventory.ammo(AmmoType::Bullets);
    inventory.use_ammo(AmmoType::Bullets, bullets - 1);
    let mut shots = 0;
    let mut sounds = Vec::new();
    for _ in 0..12 {
        if let Some(WeaponAttack::GunShots { .. }) =
            step(&mut weapon, true, true, &mut inventory)
        {
            shots += 1;
        }
        sounds.extend(weapon.take_sound());
    }
    assert_eq!(shots, 1);
    assert_eq!(sounds, [SoundEffect::Pistol]);
}

#[test]
fn slot_one_toggles_the_chainsaw_with_berserk_or_the_fists_option() {
    let (mut weapon, mut inventory) = ready_with(WeaponType::Chainsaw);
    select_slot(&mut inventory, 1, false);
    assert_eq!(inventory.pending_weapon(), None);
    select_slot(&mut inventory, 1, true);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Fist));
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(inventory.ready_weapon(), WeaponType::Fist);
    select_slot(&mut inventory, 1, true);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Chainsaw));
    tics_until_ready(&mut weapon, &mut inventory);
    give(&mut inventory, DoomPickupKind::Berserk);
    tics_until_ready(&mut weapon, &mut inventory);
    select_slot(&mut inventory, 1, false);
    tics_until_ready(&mut weapon, &mut inventory);
    assert_eq!(inventory.ready_weapon(), WeaponType::Chainsaw);
    select_slot(&mut inventory, 1, false);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Fist));
}

#[test]
fn a_state_with_a_place_of_its_own_moves_the_weapon_there_at_once() {
    let mut game = GameDefinitions::builtin().clone();
    let fire = game.first_state(ActorClass::Pistol, StateLabel::Fire).unwrap();
    let state = *game.state(fire).unwrap();
    game.replace_state(fire, State { misc: [21, 50], ..state });
    let game = Box::leak(Box::new(game));
    let mut inventory = PlayerInventory::new(game);
    let mut weapon = PlayerWeapon::bring_up(game, &mut inventory).unwrap();
    shots(&mut weapon, &mut inventory, |_| false, 16);
    assert_eq!(weapon.offset(1.0), [0.0, WEAPON_TOP]);
    shots(&mut weapon, &mut inventory, |_| true, 1);
    // From the start of the tic on, and whatever the setting for the bob.
    for (alpha, bob) in [(0.0, 1.0), (0.5, 1.0), (1.0, 0.0)] {
        assert_eq!(weapon.offset_with_bob(alpha, bob), [20.0, 50.0]);
    }
    // Ready again, it is back at rest.
    shots(&mut weapon, &mut inventory, |_| false, 30);
    assert_eq!(weapon.offset(1.0), [0.0, WEAPON_TOP]);
}

/// The pistol with a change by a patch, raised.
fn changed_pistol(
    change: impl FnOnce(&mut WeaponDefinition),
) -> (PlayerWeapon, PlayerInventory) {
    let mut game = GameDefinitions::builtin().clone();
    let mut pistol = game.weapon(WeaponType::Pistol);
    change(&mut pistol);
    game.replace_weapon(WeaponType::Pistol, pistol);
    let game: &'static GameDefinitions = Box::leak(Box::new(game));
    let mut inventory = PlayerInventory::new(game);
    let mut weapon = PlayerWeapon::bring_up(game, &mut inventory).unwrap();
    for _ in 0..16 {
        step(&mut weapon, false, true, &mut inventory);
    }
    (weapon, inventory)
}

#[test]
fn a_weapon_uses_as_much_ammunition_per_shot_as_a_patch_says() {
    let (mut weapon, mut inventory) =
        changed_pistol(|pistol| pistol.ammo_per_shot = Some(20));
    // 50 bullets are enough for two shots.
    assert_eq!(shots(&mut weapon, &mut inventory, |_| true, 100).len(), 2);
    assert_eq!(inventory.ammo(AmmoType::Bullets), 10);
}

#[test]
fn only_silent_weapons_alert_nobody() {
    for silent in [false, true] {
        let (mut weapon, mut inventory) = changed_pistol(|pistol| {
            if silent {
                pistol.flags = WeaponFlags::from_bits(WeaponFlag::Silent.bit());
            }
        });
        step(&mut weapon, true, true, &mut inventory);
        assert_eq!(weapon.take_noise(), !silent);
    }
}

#[test]
fn the_new_weapons_are_on_keys_8_and_9() {
    let mut inventory = PlayerInventory::new(GameDefinitions::with_id24());
    select_slot(&mut inventory, 8, false);
    assert_eq!(inventory.pending_weapon(), None);
    inventory.give_all_weapons(false);
    assert_eq!(inventory.ammo(AmmoType::Fuel), 150);
    let (keys, weapons) =
        ([8, 9], [WeaponType::Incinerator, WeaponType::CalamityBlade]);
    for (key, weapon) in keys.into_iter().zip(weapons) {
        select_slot(&mut inventory, key, false);
        assert_eq!(inventory.bring_up_weapon(), weapon);
        assert_eq!(inventory.ready_ammo(), Some(AmmoType::Fuel));
    }
    for kind in [AmmoType::Bullets, AmmoType::Shells, AmmoType::Cells] {
        inventory.set_ammo(kind, 0);
    }
    inventory.set_ammo(AmmoType::Rockets, 0);
    // The chainsaw comes before both.
    inventory.change_for_ammo(PlayerKeys::default());
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Chainsaw));
}

#[test]
fn an_empty_weapon_changes_to_one_with_enough_fuel() {
    let mut inventory = PlayerInventory::new(GameDefinitions::with_id24());
    for weapon in [WeaponType::Incinerator, WeaponType::CalamityBlade] {
        give(&mut inventory, DoomPickupKind::Weapon(weapon));
    }
    inventory.set_ammo(AmmoType::Bullets, 0);
    let mut best = |fuel| {
        inventory.set_ammo(AmmoType::Fuel, fuel);
        inventory.change_for_ammo(PlayerKeys::default());
        inventory.pending_weapon()
    };
    assert_eq!(best(1), Some(WeaponType::Incinerator));
    assert_eq!(best(0), Some(WeaponType::Fist));
}

#[test]
fn only_id24_has_the_new_weapons() {
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    inventory.give_all_weapons(false);
    assert!(!inventory.owns_weapon(WeaponType::Incinerator));
    assert_eq!(inventory.ammo(AmmoType::Fuel), 0);
    let before = inventory;
    select_slot(&mut inventory, 8, false);
    select_slot(&mut inventory, 9, false);
    assert_eq!(inventory, before);
}

#[test]
fn the_incinerator_burns_fuel_while_attack_is_held() {
    let game = GameDefinitions::with_id24();
    let mut inventory = PlayerInventory::new(game);
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Incinerator));
    let mut weapon = PlayerWeapon::bring_up(game, &mut inventory).unwrap();
    for _ in 0..20 {
        step(&mut weapon, false, true, &mut inventory);
    }
    assert_eq!(weapon.state().label().unwrap(), StateLabel::Ready);
    // A flame comes with its sound in the same tic, unlike other shots.
    let is_flame = |attack: &WeaponAttack| {
        let flame = ActionFunction::WeaponProjectile;
        matches!(attack, WeaponAttack::Custom { action, .. } if *action == flame)
    };
    let mut fired = 0;
    for level_tics in 0..35 {
        let mut input = WeaponInput {
            attack: true,
            alive: true,
            bob: 0.0,
            level_tics,
            inventory: &mut inventory,
            keys: PlayerKeys::default(),
            random: &mut GameplayRandom::new_game(),
            attacks: Vec::new(),
        };
        weapon.tic(&mut input);
        fired += input.attacks.iter().filter(|it| is_flame(it)).count();
    }
    assert!(fired > 1);
    let used = usize::from(20 - inventory.ammo(AmmoType::Fuel));
    assert_eq!(used, fired);
}

/// An inventory with every weapon of ID24's game, after `change`.
fn all_weapons_after(
    change: impl FnOnce(&mut GameDefinitions),
) -> PlayerInventory {
    let mut game = GameDefinitions::with_id24().clone();
    change(&mut game);
    let mut inventory = PlayerInventory::new(Box::leak(Box::new(game)));
    inventory.give_all_weapons(false);
    inventory
}

/// Changes when `weapon` can be chosen.
fn choice(
    game: &mut GameDefinitions,
    weapon: WeaponType,
    change: impl FnOnce(&mut WeaponChoice),
) {
    let mut definition = game.weapon(weapon);
    change(&mut definition.choice);
    game.replace_weapon(weapon, definition);
}

#[test]
fn a_key_goes_down_the_weapons_of_its_slot_by_priority() {
    let mut inventory = all_weapons_after(|game| {
        choice(game, WeaponType::PlasmaRifle, |it| {
            (it.slot, it.slot_priority) = (3, 9);
        });
    });
    let mut chosen = Vec::new();
    for _ in 0..4 {
        select_slot(&mut inventory, 3, false);
        chosen.push(inventory.bring_up_weapon());
    }
    let expected = [
        WeaponType::PlasmaRifle,
        WeaponType::SuperShotgun,
        WeaponType::Shotgun,
        WeaponType::PlasmaRifle,
    ];
    assert_eq!(chosen, expected);
    select_slot(&mut inventory, 6, false);
    assert_eq!(inventory.pending_weapon(), None);
}

#[test]
fn an_empty_weapon_changes_by_priority() {
    let mut inventory = all_weapons_after(|game| {
        choice(game, WeaponType::CalamityBlade, |it| it.switch_priority = 20);
    });
    inventory.change_for_ammo(PlayerKeys::default());
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::CalamityBlade));
}

#[test]
fn owned_weapons_and_items_bar_a_weapon_or_allow_it() {
    let mut inventory = all_weapons_after(|game| {
        choice(game, WeaponType::RocketLauncher, |it| {
            // The red skull lets it be chosen in spite of the shotgun.
            (it.barred_by_weapon, it.allowed_by_item) = (Some(2), Some(6));
        });
    });
    let mut keys = PlayerKeys::default();
    inventory.select_slot(5, false, keys);
    assert_eq!(inventory.pending_weapon(), None);
    keys.give(KeyColor::Red, KeyItem::Skull);
    inventory.select_slot(5, false, keys);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::RocketLauncher));
}

#[test]
fn a_patch_says_what_the_player_starts_with() {
    let mut game = GameDefinitions::with_id24().clone();
    choice(&mut game, WeaponType::Pistol, |it| it.initial_owned = false);
    choice(&mut game, WeaponType::Chaingun, |it| {
        (it.initial_owned, it.initial_raised) = (true, true);
    });
    let inventory = PlayerInventory::new(Box::leak(Box::new(game)));
    assert_eq!(inventory.ready_weapon(), WeaponType::Chaingun);
    assert!(inventory.owns_weapon(WeaponType::Fist));
    assert!(!inventory.owns_weapon(WeaponType::Pistol));
}

/// ID24's game with a weapon on key 4 that fires as the chaingun does, but
/// with ammunition of its own.
fn game_with_an_added_weapon() -> &'static GameDefinitions {
    let mut game = GameDefinitions::with_id24().clone();
    let (weapon, kind) =
        (game.add_weapon(100).unwrap(), game.add_ammo(100).unwrap());
    let ammo = AmmoDefinition { max: 70, per_clip: 7, ..game.ammo(kind) };
    game.replace_ammo(kind, ammo);
    let chaingun = game.weapon(WeaponType::Chaingun);
    let added = WeaponDefinition {
        ammo_type: Some(kind),
        ammo_per_shot: Some(1),
        choice: WeaponChoice { slot: 4, slot_priority: 1, ..chaingun.choice },
        ..chaingun
    };
    game.replace_weapon(weapon, added);
    Box::leak(Box::new(game))
}

#[test]
fn a_weapon_that_a_patch_adds_works_and_is_saved() {
    let (added, kind) = (WeaponType::Added(0), AmmoType::Added(0));
    let game = game_with_an_added_weapon();
    let mut inventory = PlayerInventory::new(game);
    give(&mut inventory, DoomPickupKind::Weapon(added));
    assert_eq!(inventory.ammo(kind), 14);
    assert_eq!(inventory.max_ammo(kind), 70);
    let mut weapon = PlayerWeapon::bring_up(game, &mut inventory).unwrap();
    for _ in 0..20 {
        step(&mut weapon, false, true, &mut inventory);
    }
    let fired = (0..9)
        .filter_map(|_| step(&mut weapon, true, true, &mut inventory))
        .count();
    assert!(fired > 1);
    assert_eq!(usize::from(inventory.ammo(kind)), 14 - fired);
    // The chaingun on the same key comes after it.
    give(&mut inventory, DoomPickupKind::Weapon(WeaponType::Chaingun));
    inventory.bring_up_weapon();
    select_slot(&mut inventory, 4, false);
    assert_eq!(inventory.bring_up_weapon(), added);

    let saved = serde_json::to_string(&inventory).unwrap();
    let mut restored: PlayerInventory = serde_json::from_str(&saved).unwrap();
    restored.set_definitions(game);
    assert_eq!(restored.ammo(kind), inventory.ammo(kind));
    assert_eq!(restored.weapon_bits(), inventory.weapon_bits());
    assert_eq!(restored.ready_weapon(), added);
}

#[test]
fn saves_from_before_the_new_ammunition_still_load() {
    let inventory = PlayerInventory::new(GameDefinitions::builtin());
    let saved = serde_json::to_value(inventory).unwrap();
    // Such a save has neither, and neither do those of today without any.
    let ammo = saved["ammo"].as_object().unwrap();
    assert!(!ammo.contains_key("added") && !ammo.contains_key("fuel"));
    let restored: PlayerInventory = serde_json::from_value(saved).unwrap();
    assert_eq!(restored.ammo(AmmoType::Bullets), 50);
    assert_eq!(restored.ammo(AmmoType::Fuel), 0);
}

#[test]
fn an_added_weapon_without_states_cannot_be_chosen() {
    let mut inventory = all_weapons_after(|game| {
        let weapon = game.add_weapon(100).unwrap();
        choice(game, weapon, |it| (it.slot, it.switch_priority) = (4, 99));
    });
    assert!(inventory.owns_weapon(WeaponType::Added(0)));
    select_slot(&mut inventory, 4, false);
    assert_eq!(inventory.pending_weapon(), Some(WeaponType::Chaingun));
}
