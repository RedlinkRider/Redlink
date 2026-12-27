use super::*;
use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::ActorClass;

/// A room 128 units high with a one-sided wall across `x = 128`, and a
/// zombieman at the origin with these flags, high up and pushed.
fn thrown(
    flags: ActorFlags,
    feet_z: f64,
    momentum: [f64; 3],
) -> (RuntimeLevel, ActorId) {
    let point = |x, y| MapPoint { x, y };
    let (a, b) = (point(-512., -512.), point(128., -512.));
    let (c, d) = (point(128., 512.), point(-512., 512.));
    let walls = [(a, b), (b, c), (c, d), (d, a)]
        .map(|(start, end)| (start, end, Some(0), None, 0));
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &walls, point(0., 0.));
    let id = level.add_test_monster(point(0., 0.), 3004);
    let actor = level.actor_mut(id).unwrap();
    actor.flags = flags;
    actor.feet_z = feet_z;
    actor.grounded = false;
    actor.momentum = momentum;
    (level, id)
}

fn bouncer() -> ActorFlags {
    ActorFlags { bounces: true, ..ActorFlags::default() }
}

#[test]
fn bouncers_keep_less_the_less_they_float() {
    let flags = |float, dropoff| ActorFlags { float, dropoff, ..bouncer() };
    assert_eq!(floor_bounce(flags(false, true), 100, -10.), 4.5);
    assert_eq!(floor_bounce(flags(true, false), 100, -10.), 7.);
    assert_eq!(floor_bounce(flags(true, true), 100, -10.), 8.5);
    let floats_free = ActorFlags { no_gravity: true, ..bouncer() };
    assert_eq!(floor_bounce(floats_free, 100, -10.), 10.);
    // 4 tics of gravity for a mass of 100 are 1.5625.
    assert_eq!(floor_bounce(bouncer(), 100, -3.), 0.);
}

#[test]
fn a_dropped_bouncer_comes_to_rest_on_the_floor() {
    let (mut level, id) = thrown(bouncer(), 60., [0., 0., 0.]);
    let mut bounces = 0;
    let mut falling = false;
    for _ in 0..350 {
        level.step_actors(None);
        let rise = level.actor(id).unwrap().momentum[2];
        bounces += u32::from(falling && rise > 0.);
        falling = rise < 0.;
    }
    let actor = level.actor(id).unwrap();
    assert!(bounces >= 1);
    assert_eq!((actor.feet_z, actor.momentum[2]), (0., 0.));
    assert!(actor.grounded());
}

#[test]
fn walls_turn_a_bouncer_around() {
    for (no_gravity, after) in [(true, -10.), (false, -5.)] {
        let flags = ActorFlags { no_gravity, ..bouncer() };
        let (mut level, id) = thrown(flags, 60., [10., 4., 0.]);
        level.actor_mut(id).unwrap().state = None;
        for _ in 0..30 {
            level.move_horizontally(id, None);
            if level.actor(id).unwrap().momentum[0] < 0. {
                break;
            }
        }
        let [x, y, _] = level.actor(id).unwrap().momentum;
        assert_eq!((x, y), (after, 4.));
    }
}

#[test]
fn a_bouncing_missile_leaves_floors_and_ceilings_but_bursts_at_walls() {
    let (mut level, shooter) = thrown(ActorFlags::default(), 0., [0.; 3]);
    level.patch_test_definitions(|game| {
        let mut ball = *game.actor(ActorClass::DoomImpBall);
        ball.flags.bounces = true;
        let number = ActorClass::DoomImpBall.thing_number().unwrap();
        game.replace_thing(number, ball);
    });
    // Steeply down, away from the wall and then into it.
    let position = MapPoint { x: 40., y: 0. };
    let aim = SightBody { position, feet_z: -120., height: 56. };
    let ball = level
        .spawn_missile(shooter, ActorClass::DoomImpBall, aim, None)
        .unwrap();
    let (mut rose, mut fell_again) = (false, false);
    for _ in 0..14 {
        level.step_actors(None);
        let actor = level.actor(ball).unwrap();
        assert_eq!(actor.shooter, Some(ActorTarget::Actor(shooter)));
        rose |= actor.momentum[2] == 30.;
        fell_again |= rose && actor.momentum[2] == -30.;
    }
    assert!(rose && fell_again);
    assert_eq!(level.actor(ball).map(|it| it.momentum), Some([0.; 3]));
}
