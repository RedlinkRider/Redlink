use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::ActorTarget;
use crate::movers::tests::{ROOM_B, corridor, p};
use redlink_definitions::{CompatOption, CompatOptions};

const ZOMBIEMAN: u16 = 3004;
const DOG_NUMBER: u16 = 888;

fn body(x: f64, feet_z: f64) -> SightBody {
    SightBody { position: p(x, 0.), feet_z, height: 56. }
}

/// The two rooms of the corridor, the eastern one `depth` below the rest.
fn ledge(
    level: CompatLevel,
    options: CompatOptions,
    depth: f64,
) -> RuntimeLevel {
    let mut room = corridor(128., p(-100., 0.), &[]);
    room.set_test_profile(
        CompatibilityProfile::new(GameFamily::Doom, level)
            .with_options(options),
    );
    room.set_test_planes(ROOM_B, (-depth, 128.));
    room
}

#[test]
fn mbf_monsters_step_back_from_a_ledge_they_hang_over() {
    for (rules, recovers) in [
        (CompatLevel::Boom, false),
        (CompatLevel::Mbf, true),
        (CompatLevel::Mbf21, true),
    ] {
        let mut level = ledge(rules, CompatOptions::default(), 64.);
        let id = level.add_test_monster(p(8., 0.), ZOMBIEMAN);
        level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
        let back = level.away_from_ledge(id);
        assert_eq!(back, recovers.then_some([-32., 0.]), "{rules:?}");
    }
    let mut low = ledge(CompatLevel::Mbf, CompatOptions::default(), 24.);
    let id = low.add_test_monster(p(8., 0.), ZOMBIEMAN);
    assert_eq!(low.away_from_ledge(id), None);
}

#[test]
fn a_push_moves_mbf21_monsters_over_a_ledge_only_on_a_conveyor() {
    for (rules, carried, crosses) in [
        (CompatLevel::Mbf, false, true),
        (CompatLevel::Mbf21, false, false),
        (CompatLevel::Mbf21, true, true),
    ] {
        let mut level = ledge(rules, CompatOptions::default(), 64.);
        let id = level.add_test_monster(p(-10., 0.), ZOMBIEMAN);
        let actor = level.actor_mut(id).unwrap();
        actor.momentum = [12., 0., 0.];
        actor.carried = carried;
        level.move_horizontally(id, None);
        let actor = level.actor(id).unwrap();
        assert_eq!(actor.position().x > -10., crosses, "{rules:?} {carried}");
        assert!(!actor.carried);
    }
}

#[test]
fn monsters_climb_steep_stairs_if_the_wad_says_so() {
    // Three floors, each 20 below the last, all within one body's reach.
    for climbs in [false, true] {
        let options =
            CompatOptions::default().with(CompatOption::Monkeys, climbs);
        let mut level = ledge(CompatLevel::Mbf, options, 40.);
        level.set_test_planes(0, (-20., 128.));
        let id = level.add_test_monster(p(-10., 0.), ZOMBIEMAN);
        let actor = level.actor(id).unwrap();
        let flags = actor.flags();
        let step = level.try_move(actor, p(-2., 0.), flags, None);
        assert_eq!(step.is_ok(), climbs);
    }
}

#[test]
fn a_dog_jumps_down_to_its_friend() {
    for (rules, friend, jumps) in [
        (CompatLevel::Mbf, true, true),
        (CompatLevel::Mbf, false, false),
        (CompatLevel::Boom, true, false),
    ] {
        let mut level = ledge(rules, CompatOptions::default(), 100.);
        let id = level.add_test_monster(p(-20., 0.), DOG_NUMBER);
        let dog = level.actor_mut(id).unwrap();
        dog.flags.friend = friend;
        dog.target = Some(ActorTarget::Player);
        let player = Some(body(100., -100.));
        let tried =
            (0..50).any(|_| level.jumps_to_friend(id, p(10., 0.), player));
        assert_eq!(tried, jumps, "{rules:?} {friend}");
        // It does not jump up, or down to where its friend is not.
        let above = Some(body(100., 0.));
        assert!(!level.jumps_to_friend(id, p(10., 0.), above));
    }
    let level = ledge(CompatLevel::Mbf, CompatOptions::default(), 100.);
    let mut level = level;
    let id = level.add_test_monster(p(-20., 0.), DOG_NUMBER);
    let dog = level.actor(id).unwrap();
    assert!(level.falls_free(dog, -100.) && !level.falls_free(dog, -24.));
}
