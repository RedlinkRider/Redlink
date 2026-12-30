//! Picking up items.

use std::ops::ControlFlow;

use redlink_definitions::{
    AmmoDefinition, GameDefinitions, MiscDefinition, WeaponDefinition,
};

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{SkillLevel, SoundOrigin};
use crate::things::DoomPickupKind;

#[test]
fn baby_and_nightmare_double_ammo_pickups() {
    let mut baby = PlayerInventory::new(GameDefinitions::builtin());
    assert!(baby.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Baby,
        false
    ));
    assert_eq!(baby.ammo(AmmoType::Bullets), 70);

    let mut medium = PlayerInventory::new(GameDefinitions::builtin());
    assert!(medium.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Medium,
        false
    ));
    assert_eq!(medium.ammo(AmmoType::Bullets), 60);

    let mut nightmare = PlayerInventory::new(GameDefinitions::builtin());
    assert!(nightmare.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Nightmare,
        false
    ));
    assert_eq!(nightmare.ammo(AmmoType::Bullets), 70);
}

#[test]
fn player_contacts_are_separate_from_the_motion_only_update() {
    let mut map = level(&[]);
    let item = map.add_test_thing(p(8.0, 0.0), 0.0, 2048, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let inventory = body.inventory();

    body.run_tics(&map, PlayerCommand::default(), 1);
    assert_eq!(body.inventory(), inventory);
    assert!(!map.thing_collected(item));

    let mut world = crate::World::new(map, body);
    world.tick(PlayerCommand::default(), false);
    assert!(world.level().thing_collected(item));
}

#[test]
fn blue_armor_is_refused_at_200_points_from_armor_bonuses() {
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    for _ in 0..200 {
        inventory.apply_pickup(
            DoomPickupKind::ArmorBonus,
            SkillLevel::Medium,
            false,
        );
    }
    assert_eq!((inventory.armor(), inventory.armor_class()), (200, 1));
    assert!(!inventory.apply_pickup(
        DoomPickupKind::BlueArmor,
        SkillLevel::Medium,
        false
    ));
    assert_eq!(inventory.armor_class(), 1);
    // A mega sphere is taken, but leaves that armor alone, too.
    assert!(inventory.apply_pickup(
        DoomPickupKind::MegaSphere,
        SkillLevel::Medium,
        false
    ));
    assert_eq!((inventory.armor(), inventory.armor_class()), (200, 1));
}

#[test]
fn bonuses_and_soul_spheres_are_taken_without_need() {
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    inventory.apply_pickup(
        DoomPickupKind::MegaSphere,
        SkillLevel::Medium,
        false,
    );
    let full = inventory;
    for pickup in [
        DoomPickupKind::HealthBonus,
        DoomPickupKind::ArmorBonus,
        DoomPickupKind::SoulSphere,
    ] {
        assert!(inventory.apply_pickup(pickup, SkillLevel::Medium, false));
        assert_eq!(inventory, full);
    }
}

#[test]
fn health_armor_and_ammo_pickups_update_inventory_and_collect_once() {
    let mut map = level(&[]);
    let stimpack = map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let blue_armor = map.add_test_thing(p(12.0, 0.0), 0.0, 2019, 0);
    let bullet_box = map.add_test_thing(p(16.0, 0.0), 0.0, 2048, 0);
    let unsupported_thing = map.add_test_thing(p(20.0, 0.0), 0.0, 3001, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 90;
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    let inventory = body.inventory();
    assert_eq!(inventory.health(), 100);
    assert_eq!(inventory.armor(), 200);
    assert_eq!(inventory.armor_class(), 2);
    assert_eq!(inventory.ammo(AmmoType::Bullets), 100);
    assert!(map.thing_collected(stimpack));
    assert!(map.thing_collected(blue_armor));
    assert!(map.thing_collected(bullet_box));
    assert!(!map.thing_collected(unsupported_thing));
    assert_eq!(map.thing_pickup_revision(), 3);
    assert_eq!(body.bonus_count, 18, "each pickup adds to the gold flash");

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );
    assert_eq!(body.inventory(), inventory);
    assert_eq!(map.thing_pickup_revision(), 3);
}

#[test]
fn successful_pickup_emits_one_matching_sound_event() {
    let mut map = level(&[]);
    map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 90;
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );

    let events: Vec<_> = map.take_sound_events().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].effect, redlink_definitions::SoundEffect::ItemPickup);
    assert_eq!(events[0].origin, SoundOrigin::Anonymous);
    assert_eq!(events[0].position, None);
}

#[test]
fn refused_full_inventory_pickup_emits_no_sound_event() {
    let mut map = level(&[]);
    map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );

    assert_eq!(map.take_sound_events().count(), 0);
}

#[test]
fn powerup_pickups_set_doom_power_state_and_persistent_map_access() {
    let mut map = level(&[]);
    let invulnerability = map.add_test_thing(p(8.0, 0.0), 0.0, 2022, 0);
    let invisibility = map.add_test_thing(p(8.0, 0.0), 0.0, 2024, 0);
    let radiation_suit = map.add_test_thing(p(8.0, 0.0), 0.0, 2025, 0);
    let computer_map = map.add_test_thing(p(8.0, 0.0), 0.0, 2026, 0);
    let duplicate_map = map.add_test_thing(p(8.0, 0.0), 0.0, 2026, 0);
    let light_amplification = map.add_test_thing(p(8.0, 0.0), 0.0, 2045, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );

    let powers = body.inventory().powers();
    assert_eq!(powers.invulnerability_tics(), 30 * 35);
    assert_eq!(powers.invisibility_tics(), 60 * 35);
    assert_eq!(powers.radiation_suit_tics(), 60 * 35);
    assert_eq!(powers.light_amplification_tics(), 120 * 35);
    assert!(powers.computer_map());
    assert!(map.thing_collected(invulnerability));
    assert!(map.thing_collected(invisibility));
    assert!(map.thing_collected(radiation_suit));
    assert!(map.thing_collected(computer_map));
    assert!(!map.thing_collected(duplicate_map));
    assert!(map.thing_collected(light_amplification));
}

#[test]
fn berserk_heals_to_one_hundred_and_remains_active() {
    let mut map = level(&[]);
    let berserk = map.add_test_thing(p(8.0, 0.0), 0.0, 2023, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 30;

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().health(), 100);
    assert!(body.inventory().powers().berserk());
    assert!(map.thing_collected(berserk));
}

#[test]
fn timed_powerups_advance_on_classic_tics_and_expire() {
    let mut map = level(&[]);
    let invulnerability = map.add_test_thing(p(8.0, 0.0), 0.0, 2022, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );
    assert!(map.thing_collected(invulnerability));

    body.run_tics(&map, PlayerCommand::default(), 1050);

    assert_eq!(body.inventory().powers().invulnerability_tics(), 0);
}

#[test]
fn mega_sphere_sets_health_and_blue_armor_values() {
    let mut map = level(&[]);
    let mega_sphere = map.add_test_thing(p(8.0, 0.0), 0.0, 83, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 25;

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().health(), 200);
    assert_eq!(body.inventory().armor(), 200);
    assert_eq!(body.inventory().armor_class(), 2);
    assert!(map.thing_collected(mega_sphere));
}

#[test]
fn pickups_use_dooms_vertical_reach_from_the_players_feet() {
    let mut map = level(&[]);
    let lower_edge = map.add_test_thing(p(8.0, 0.0), -8.0, 2007, 0);
    let too_low = map.add_test_thing(p(8.0, 0.0), -9.0, 2008, 0);
    let upper_edge = map.add_test_thing(p(8.0, 0.0), 56.0, 2048, 0);
    let too_high = map.add_test_thing(p(8.0, 0.0), 57.0, 2046, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    assert!(map.thing_collected(lower_edge));
    assert!(!map.thing_collected(too_low));
    assert!(map.thing_collected(upper_edge));
    assert!(!map.thing_collected(too_high));
}

#[test]
fn full_inventory_does_not_consume_a_pickup_without_an_effect() {
    let mut map = level(&[]);
    let stimpack = map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );
    assert!(!map.thing_collected(stimpack));
    assert_eq!(map.thing_pickup_revision(), 0);
}

#[test]
fn a_dropped_clip_gives_half_the_ammo_and_disappears() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let zombieman = map.add_test_monster(p(30.0, 0.0), 3004);
    map.damage_actor(zombieman, 20, None);
    let revision = map.thing_pickup_revision();

    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 55);
    assert!(!map.actors().any(|actor| actor.is_dropped()));
    assert_eq!(map.thing_pickup_revision(), revision + 1);
}

#[test]
fn weapon_pickups_give_the_weapon_and_two_clips_or_one_when_dropped() {
    let shotgun = DoomPickupKind::Weapon(WeaponType::Shotgun);
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    assert!(inventory.owns_weapon(WeaponType::Fist));
    assert!(inventory.owns_weapon(WeaponType::Pistol));
    assert!(!inventory.owns_weapon(WeaponType::Shotgun));

    assert!(inventory.apply_pickup(shotgun, SkillLevel::Medium, false));
    assert!(inventory.owns_weapon(WeaponType::Shotgun));
    assert_eq!(inventory.ammo(AmmoType::Shells), 8);
    assert!(inventory.apply_pickup(shotgun, SkillLevel::Medium, true));
    assert_eq!(inventory.ammo(AmmoType::Shells), 12);
    assert!(inventory.apply_pickup(shotgun, SkillLevel::Baby, true));
    assert_eq!(inventory.ammo(AmmoType::Shells), 20);
}

#[test]
fn an_owned_weapon_without_ammo_stays_where_it_lies() {
    let chainsaw = DoomPickupKind::Weapon(WeaponType::Chainsaw);
    let mut inventory = PlayerInventory::new(GameDefinitions::builtin());
    assert!(inventory.apply_pickup(chainsaw, SkillLevel::Medium, false));
    assert!(inventory.owns_weapon(WeaponType::Chainsaw));
    assert!(!inventory.apply_pickup(chainsaw, SkillLevel::Medium, false));
}

#[test]
fn a_patch_changes_what_ammunition_and_weapons_give() {
    let mut game = GameDefinitions::builtin().clone();
    let ammo = AmmoDefinition { max: 60, per_clip: 7, ..Default::default() };
    game.replace_ammo(AmmoType::Cells, ammo);
    // The shotgun uses cells, and the pistol nothing.
    for (weapon, ammo_type) in [
        (WeaponType::Shotgun, Some(AmmoType::Cells)),
        (WeaponType::Pistol, None),
    ] {
        let old = game.weapon(weapon);
        game.replace_weapon(weapon, WeaponDefinition { ammo_type, ..old });
    }
    let mut inventory = PlayerInventory::new(Box::leak(Box::new(game)));
    assert_eq!(inventory.ready_ammo(), None);
    let mut cells_after = |pickup, dropped| {
        inventory.apply_pickup(pickup, SkillLevel::Medium, dropped);
        (inventory.ammo(AmmoType::Cells), inventory.max_ammo(AmmoType::Cells))
    };
    let shotgun = DoomPickupKind::Weapon(WeaponType::Shotgun);
    assert_eq!(cells_after(shotgun, true), (7, 60));
    assert_eq!(cells_after(shotgun, false), (21, 60));
    assert_eq!(cells_after(DoomPickupKind::EnergyCell, false), (28, 60));
    assert_eq!(cells_after(DoomPickupKind::EnergyCellPack, false), (60, 60));
    assert_eq!(cells_after(DoomPickupKind::Backpack, false), (67, 120));
    assert_eq!(inventory.ammo(AmmoType::Shells), 4);
}

#[test]
fn a_patch_sets_each_amount_of_ammunition() {
    let mut game = GameDefinitions::with_id24().clone();
    let shells = AmmoDefinition {
        max: 200,
        per_clip: 1,
        initial: 3,
        max_upgraded: Some(210),
        box_amount: Some(10),
        backpack_amount: Some(20),
        weapon_amount: Some(30),
        dropped_weapon: Some(2),
        skill_factors: [0x1_8000, 0x1_0000, 0x1_0000, 0x1_0000, 0],
        ..Default::default()
    };
    game.replace_ammo(AmmoType::Shells, shells);
    let start = PlayerInventory::new(Box::leak(Box::new(game)));
    assert_eq!(start.ammo(AmmoType::Shells), 3);
    let gained = |pickup, skill, dropped| {
        let mut inventory = start;
        inventory.apply_pickup(pickup, skill, dropped);
        inventory.ammo(AmmoType::Shells) - 3
    };
    let shotgun = DoomPickupKind::Weapon(WeaponType::Shotgun);
    let (medium, backpack) = (SkillLevel::Medium, DoomPickupKind::Backpack);
    assert_eq!(gained(DoomPickupKind::ShellBox, medium, false), 10);
    // As in the original, without a number of its own.
    assert_eq!(gained(DoomPickupKind::ShellBox, medium, true), 10);
    assert_eq!(gained(backpack, medium, false), 20);
    assert_eq!(gained(shotgun, medium, false), 30);
    assert_eq!(gained(shotgun, medium, true), 2);
    assert_eq!(gained(shotgun, SkillLevel::Baby, false), 45);
    assert_eq!(gained(shotgun, SkillLevel::Nightmare, false), 0);
    let mut inventory = start;
    inventory.apply_pickup(backpack, medium, false);
    assert_eq!(inventory.max_ammo(AmmoType::Shells), 210);
}

#[test]
fn a_patch_changes_starting_health_and_what_armor_and_spheres_give() {
    let mut game = GameDefinitions::builtin().clone();
    game.replace_misc(MiscDefinition {
        initial_health: 80,
        max_health: 90,
        max_armor: 250,
        blue_armor_class: 3,
        max_soulsphere: 300,
        soulsphere_health: 150,
        megasphere_health: 280,
        idfa_armor: 50,
        idfa_armor_class: 1,
        ..game.misc()
    });
    let bullets = game.ammo(AmmoType::Bullets);
    let none = AmmoDefinition { initial: 0, ..bullets };
    game.replace_ammo(AmmoType::Bullets, none);
    let mut inventory = PlayerInventory::new(Box::leak(Box::new(game)));
    let start = (inventory.health(), inventory.ammo(AmmoType::Bullets));
    assert_eq!(start, (80, 0));
    let mut after = |pickup| {
        let taken = inventory.apply_pickup(pickup, SkillLevel::Medium, false);
        (taken, inventory.health(), inventory.armor(), inventory.armor_class())
    };
    let blue = DoomPickupKind::BlueArmor;
    assert_eq!(after(DoomPickupKind::HealthBonus), (true, 81, 0, 0));
    assert_eq!(after(DoomPickupKind::SoulSphere), (true, 231, 0, 0));
    assert_eq!(after(DoomPickupKind::HealthBonus), (true, 90, 0, 0));
    assert_eq!(after(blue), (true, 90, 300, 3));
    assert_eq!(after(DoomPickupKind::GreenArmor), (false, 90, 300, 3));
    assert_eq!(after(DoomPickupKind::MegaSphere), (true, 280, 300, 3));
    assert_eq!(after(DoomPickupKind::ArmorBonus), (true, 280, 250, 3));
    // The third class takes half of the damage, as the second does.
    assert_eq!(inventory.apply_damage(20), (10, 10));
    inventory.give_all_weapons(false);
    assert_eq!((inventory.armor(), inventory.armor_class()), (50, 1));
    inventory.give_all_weapons(true);
    assert_eq!((inventory.armor(), inventory.armor_class()), (200, 2));
}

#[test]
fn by_mbf21s_rules_flags_decide_what_new_ammunition_changes_to() {
    let mut game = GameDefinitions::builtin().clone();
    let old = game.weapon(WeaponType::SuperShotgun);
    let hungry = WeaponDefinition { ammo_per_shot: Some(6), ..old };
    game.replace_weapon(WeaponType::SuperShotgun, hungry);
    let game: &'static GameDefinitions = Box::leak(Box::new(game));
    let change = |rules, pickups: &[DoomPickupKind]| {
        let mut map = level(&[]);
        map.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        let mut inventory = PlayerInventory::new(game);
        inventory.follow_rules_of(&map);
        inventory.set_definitions(game);
        inventory.give_all_weapons(false);
        inventory.use_ammo(AmmoType::Shells, u16::MAX);
        for &pickup in pickups {
            inventory.apply_pickup(pickup, SkillLevel::Medium, false);
        }
        inventory.pending_weapon()
    };
    let shells = DoomPickupKind::Shells;
    let shotgun = Some(WeaponType::Shotgun);
    assert_eq!(change(CompatLevel::Mbf21, &[shells]), shotgun);
    // The second four are enough for the super shotgun.
    let both = [shells, shells];
    let super_shotgun = Some(WeaponType::SuperShotgun);
    assert_eq!(change(CompatLevel::Mbf21, &both), super_shotgun);
    assert_eq!(change(CompatLevel::Boom, &both), shotgun);
}
