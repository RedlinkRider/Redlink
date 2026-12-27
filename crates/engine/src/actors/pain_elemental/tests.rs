use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{ActorClass, StateLabel};

const PAIN_ELEMENTAL: u16 = 71;
const LOST_SOUL: u16 = 3006;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a pain elemental at the origin and, when `wall` is
/// set, a one-sided line across `x = 60`.
fn room(wall: bool) -> (RuntimeLevel, ActorId) {
    let mut lines = vec![
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    if wall {
        lines.push((point(60., -64.), point(60., 64.), Some(0), None, 0));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let id = level.add_test_monster(point(0., 0.), PAIN_ELEMENTAL);
    if let Some(actor) = level.actor_mut(id) {
        actor.target = Some(ActorTarget::Player);
    }
    (level, id)
}

fn player() -> SightBody {
    SightBody { position: point(400., 0.), feet_z: 0., height: 56. }
}

fn lost_souls(level: &RuntimeLevel) -> Vec<(MapPoint, bool, bool)> {
    level
        .actors()
        .filter(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::LostSoul)
        })
        .map(|soul| (soul.position(), soul.skull_fly, soul.is_alive()))
        .collect()
}

#[test]
fn a_pain_elemental_spits_a_charging_lost_soul_at_its_target() {
    let (mut level, id) = room(false);
    level.pain_attack(id, Some(player()));
    let souls = lost_souls(&level);
    let &[(position, charging, alive)] = souls.as_slice() else { panic!() };
    // 4 units beyond one and a half times both radii.
    assert!((position.x - 74.5).abs() < 1e-9 && position.y.abs() < 1e-9);
    assert!(charging && alive);
    // Like one the map placed, except that it already charges.
    let soul = level.actors().last().unwrap().flags();
    let class = level.definitions().actor(ActorClass::LostSoul).flags;
    assert!(soul.float && soul.no_gravity);
    assert_eq!(soul, class);
}

#[test]
fn a_lost_soul_spat_into_a_wall_dies() {
    let (mut level, id) = room(true);
    level.pain_attack(id, Some(player()));
    let souls = lost_souls(&level);
    let &[(_, _, alive)] = souls.as_slice() else { panic!() };
    assert!(!alive);
}

#[test]
fn a_dying_pain_elemental_spits_three_lost_souls() {
    let (mut level, id) = room(false);
    level.damage_actor(id, 1000, Some(player()));
    for _ in 0..70 {
        level.step_actors(Some(player()));
    }
    assert_eq!(lost_souls(&level).len(), 3);
    assert!(level.actor(id).is_none_or(|actor| {
        actor
            .state()
            .is_none_or(|state| state.label().unwrap() == StateLabel::Death)
    }));
}

#[test]
fn no_lost_soul_is_spat_beyond_twenty_on_the_map() {
    let (mut level, id) = room(false);
    for index in 0..21 {
        level.add_test_monster(
            point(-400. + f64::from(index) * 36., 400.),
            LOST_SOUL,
        );
    }
    level.pain_attack(id, Some(player()));
    assert_eq!(lost_souls(&level).len(), 21);
}

#[test]
fn lost_soul_limit_can_be_disabled() {
    let (mut level, id) = room(false);
    for index in 0..21 {
        level.add_test_monster(
            point(-400. + f64::from(index) * 36., 400.),
            LOST_SOUL,
        );
    }
    let mut flags = level.profile().flags;
    flags.lost_soul_limit = false;
    level.set_compatibility_flags(flags);
    level.pain_attack(id, Some(player()));
    assert_eq!(lost_souls(&level).len(), 22);
}

fn boom(level: &mut RuntimeLevel) {
    level.set_test_profile(crate::compat::CompatibilityProfile::new(
        crate::compat::GameFamily::Doom,
        crate::compat::CompatLevel::Boom,
    ));
}

#[test]
fn boom_knows_no_limit_of_lost_souls() {
    let (mut level, id) = room(false);
    boom(&mut level);
    for index in 0..21 {
        let x = -400. + f64::from(index) * 36.;
        level.add_test_monster(point(x, 400.), LOST_SOUL);
    }
    level.pain_attack(id, Some(player()));
    assert_eq!(lost_souls(&level).len(), 22);
}

#[test]
fn boom_spits_no_lost_soul_past_a_line_that_stops_monsters() {
    // Past the end of the wall, its extension still parts the two.
    for (flags, spat) in [(0, 1), (super::super::chase::BLOCK_MONSTERS, 0)] {
        let (mut level, id) = room(true);
        boom(&mut level);
        level.set_test_line_back(4, 0);
        level.set_test_line_flags(4, flags);
        level.pain_attack(id, Some(player()));
        assert_eq!(lost_souls(&level).len(), spat);
    }
}

#[test]
fn a_lost_soul_spat_into_the_floor_dies_in_boom_alone() {
    for in_boom in [false, true] {
        let (mut level, id) = room(false);
        if in_boom {
            boom(&mut level);
        }
        let sector = level.sector_id(0).unwrap();
        level.sector_mut(sector).unwrap().floor_height = 20.;
        level.pain_attack(id, Some(player()));
        let souls = lost_souls(&level);
        let &[(_, _, alive)] = souls.as_slice() else { panic!() };
        assert_eq!(alive, !in_boom);
    }
}
