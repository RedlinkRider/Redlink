use serde_json::{Value, from_value, json, to_value};

use super::*;
use crate::{RestoreError, WeaponType};

fn saved(world: &World) -> Value {
    to_value(world.save()).unwrap()
}

/// Goes on from `file` in a newly started world.
fn restore(file: Value) -> World {
    let mut restored = world();
    restored.restore(from_value(file).unwrap()).unwrap();
    restored
}

fn play(world: &mut World, tics: std::ops::Range<u32>) {
    for tic in tics {
        world.body_mut().hold_attack(true);
        world.tick(command(tic), false);
        world.level_mut().take_sound_events().for_each(drop);
    }
}

/// Saves `played` at `tic`, then plays both on and compares them each second.
fn check(mut played: World, tic: u32) -> World {
    let mut restored = restore(saved(&played));
    for second in 0..20 {
        let start = tic + second * COMPARE_TICS;
        assert_eq!(saved(&restored), saved(&played), "at tic {start}");
        play(&mut played, start..start + COMPARE_TICS);
        play(&mut restored, start..start + COMPARE_TICS);
    }
    played
}

#[test]
fn a_restored_world_goes_on_the_same() {
    for tic in [0, 1, 17, 100, 333] {
        let mut played = world();
        play(&mut played, 0..tic);
        let played = check(played, tic);
        assert!(played.level().kill_totals().0 > 0);
    }
}

#[test]
fn every_weapon_goes_on_the_same() {
    for slot in 1..=7 {
        let mut played = world();
        played.body_mut().give_all_weapons(true);
        played.body_mut().select_weapon_slot(slot);
        // Lowering, raising and firing.
        for tic in [3, 25, 60] {
            let mut played = played.clone();
            play(&mut played, 0..tic);
            check(played, tic);
        }
    }
}

#[test]
fn a_dead_player_stays_dead_and_can_start_again() {
    let mut played = world();
    play(&mut played, 0..10);
    played.body_mut().apply_damage(1_000);
    play(&mut played, 10..13);
    let mut played = check(played, 13);
    assert!(!played.body().is_alive());

    let mut restored = restore(saved(&played));
    for world in [&mut played, &mut restored] {
        let outcome = world.tick(PlayerCommand::default(), true);
        assert_eq!(outcome.restart, Some(Ok(())));
    }
    assert_eq!(saved(&restored), saved(&played));
}

#[test]
fn cheats_powers_and_weapons_are_kept() {
    let mut played = world();
    let body = played.body_mut();
    body.give_all_weapons(true);
    body.toggle_god_mode();
    body.toggle_power(BeholdPower::Invisibility);
    let file = saved(&played);
    let restored = restore(file.clone());
    assert_eq!(restored.body().inventory(), played.body().inventory());
    // Weapons are saved by name.
    let weapons = file.pointer("/body/inventory/weapons").unwrap();
    assert!(weapons.as_array().unwrap().contains(&json!("Chainsaw")));
}

#[test]
fn weapons_the_game_lacks_stay_unselectable() {
    let mut played = world();
    played.body_mut().give_all_weapons(true);
    let mut restored = world();
    restored.level_mut().set_missing_weapons(&[WeaponType::SuperShotgun]);
    restored.restore(played.save()).unwrap();
    restored.body_mut().select_weapon_slot(3);
    let pending = restored.body().inventory().pending_weapon();
    assert_eq!(pending, Some(WeaponType::Shotgun));
}

#[test]
fn a_restore_drops_what_the_running_world_waited_for() {
    let file = saved(&world());
    let mut running = world();
    running.set_paused(true);
    running.pending_use = true;
    running.restore(from_value(file).unwrap()).unwrap();
    assert!(running.is_paused() && !running.pending_use);
}

#[test]
fn picked_up_things_the_map_lacks_are_refused() {
    let mut bad = saved(&world());
    *bad.pointer_mut("/level/collected_things").unwrap() = json!([99]);
    let error = world().restore(from_value(bad).unwrap());
    assert_eq!(error, Err(RestoreError::NotInMap { kind: "thing", index: 99 }));
}

#[test]
fn positions_far_outside_the_map_do_not_stop_the_game() {
    for far in [1e300, -1e300, 1e15] {
        for path in
            ["/body/position/x", "/level/actors/slots/0/actor/position/x"]
        {
            let mut odd = saved(&world());
            *odd.pointer_mut(path).unwrap() = json!(far);
            let mut restored = world();
            if restored.restore(from_value(odd).unwrap()).is_ok() {
                play(&mut restored, 0..35);
            }
        }
    }
}
