use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::StateLabel;

const LOST_SOUL: u16 = 3006;
const IMP: u16 = 3001;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room, 128 units high, with a lost soul at the origin.
fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-400., 0.));
    let id = level.add_test_monster(point(0., 0.), LOST_SOUL);
    (level, id)
}

fn player_at(x: f64) -> SightBody {
    SightBody { position: point(x, 0.), feet_z: 0., height: 56. }
}

/// Wakes the lost soul with a player in front, then makes it charge
/// toward `target`.
fn charge(level: &mut RuntimeLevel, id: ActorId, target: SightBody) {
    let woke = (0..200).any(|_| {
        level.step_actors(Some(player_at(300.)));
        level.actor(id).unwrap().state().unwrap().label().unwrap()
            == StateLabel::See
    });
    assert!(woke);
    level.skull_attack(id, Some(target));
}

#[test]
fn a_charging_lost_soul_flies_at_20_units_per_tic_and_rams_the_player() {
    let (mut level, id) = room();
    let player = player_at(300.);
    charge(&mut level, id, player);
    let start = level.actor(id).unwrap().position().x;
    level.step_actors(Some(player));
    let moved = level.actor(id).unwrap().position().x - start;
    assert!((moved - 20.).abs() < 1e-9, "{moved}");

    let mut hits = Vec::new();
    for _ in 0..35 {
        level.step_actors(Some(player));
        hits.extend(level.take_player_damage());
    }
    let &[hit] = hits.as_slice() else { panic!("{hits:?}") };
    assert!(hit % 3 == 0 && (3..=24).contains(&hit), "{hit}");
    let soul = level.actor(id).unwrap();
    assert!(!soul.skull_fly);
    assert_eq!(soul.momentum, [0.0; 3]);
}

#[test]
fn a_lost_soul_rams_a_monster_in_its_way() {
    let (mut level, id) = room();
    let imp = level.add_test_monster(point(150., 0.), IMP);
    charge(&mut level, id, player_at(400.));
    let health = level.actor(imp).unwrap().health();
    for _ in 0..20 {
        level.step_actors(None);
    }
    assert!(level.actor(imp).unwrap().health() < health);
    assert!(!level.actor(id).unwrap().skull_fly);
}

#[test]
fn a_wall_ends_the_charge_on_the_next_tic() {
    let (mut level, id) = room();
    charge(&mut level, id, player_at(-400.));
    for _ in 0..40 {
        level.step_actors(None);
    }
    let soul = level.actor(id).unwrap();
    assert!(!soul.skull_fly);
    assert!(soul.position().x > -512.);
}

#[test]
fn a_lost_soul_shot_mid_charge_gets_no_pain_and_no_just_hit() {
    let (mut level, id) = room();
    charge(&mut level, id, player_at(300.));
    level.damage_actor(id, 1, Some(player_at(300.)));
    let soul = level.actor(id).unwrap();
    assert!(soul.skull_fly);
    assert!(!soul.just_hit);
    assert_ne!(soul.state().unwrap().label().unwrap(), StateLabel::Pain);
}

#[test]
fn a_charging_lost_soul_bounces_off_the_ceiling_in_mbf21() {
    for (rules, rise) in [(CompatLevel::Mbf, 0.), (CompatLevel::Mbf21, -5.)] {
        let (mut level, id) = room();
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_actor_pose(id, point(0., 0.), 70.);
        let soul = level.actor_mut(id).unwrap();
        (soul.skull_fly, soul.momentum) = (true, [20., 0., 5.]);
        level.fly_skull(id, None);
        assert_eq!(level.actor(id).unwrap().momentum[2], rise, "{rules:?}");
    }
}
