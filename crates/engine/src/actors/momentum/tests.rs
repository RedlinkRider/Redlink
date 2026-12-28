use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{
    ActorId, ActorTarget, MapPoint, PlayerHit, RuntimeLevel, SightBody,
};

const ZOMBIEMAN: u16 = 3004;
const CACODEMON: u16 = 3005;
const LOST_SOUL: u16 = 3006;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a zombieman at `monster` and, when `wall` is set, a
/// one-sided line across `x = 128`.
fn room(monster: MapPoint, wall: bool) -> (RuntimeLevel, ActorId) {
    let mut lines = vec![
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    if wall {
        lines.push((point(128., -64.), point(128., 64.), Some(0), None, 0));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0., 256.)], &lines, point(-300., 0.));
    let id = level.add_test_monster(monster, ZOMBIEMAN);
    (level, id)
}

fn attacker() -> SightBody {
    SightBody { position: point(-300., 0.), feet_z: 0., height: 56. }
}

fn momentum(level: &RuntimeLevel, id: ActorId) -> [f64; 3] {
    level.actor(id).unwrap().momentum
}

#[test]
fn damage_thrusts_the_actor_away_by_damage_over_mass() {
    let (mut level, id) = room(point(0., 0.), false);
    // A zombieman's mass is 100: 8 damage pushes 1 unit per tic.
    level.damage_actor(id, 8, Some(attacker()));
    assert_eq!(momentum(&level, id), [1., 0., 0.]);
    level.step_actors(None);
    assert_eq!(level.actor(id).unwrap().position(), point(1., 0.));
    assert_eq!(momentum(&level, id)[0], 0.90625);
}

#[test]
fn friction_stops_a_sliding_actor() {
    let (mut level, id) = room(point(0., 0.), false);
    level.damage_actor(id, 8, Some(attacker()));
    for _ in 0..35 {
        level.step_actors(None);
    }
    assert_eq!(momentum(&level, id), [0., 0., 0.]);
    // Under the 1 / (1 - 0.90625) the momentum would add up to.
    let x = level.actor(id).unwrap().position().x;
    assert!(x > 9. && x < 32. / 3.);
}

#[test]
fn damage_without_an_attacker_does_not_thrust() {
    let (mut level, id) = room(point(0., 0.), false);
    level.damage_actor(id, 8, None);
    assert_eq!(momentum(&level, id), [0., 0., 0.]);
}

#[test]
fn a_blocked_slide_stops_the_actor() {
    let (mut level, id) = room(point(100., 0.), true);
    level.damage_actor(id, 19, Some(attacker()));
    for _ in 0..6 {
        level.step_actors(None);
    }
    assert_eq!(momentum(&level, id), [0., 0., 0.]);
    assert!(level.actor(id).unwrap().position().x <= 108.);
}

#[test]
fn corpses_slide_off_ledges_that_stop_the_living_only_before_boom() {
    // A drop of 64 units beyond x = 30.
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
        (point(30., -512.), point(30., 512.), Some(0), Some(1), 0),
    ];
    let classic = CompatLevel::Doom19;
    for (rules, killed, falls) in [
        (classic, false, false),
        (classic, true, true),
        (CompatLevel::Boom, false, true),
    ] {
        let mut level = RuntimeLevel::test_level(
            &[(64., 256.), (0., 256.)],
            &lines,
            point(-300., 0.),
        );
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
        let damage = if killed { 30 } else { 19 };
        level.damage_actor(id, damage, Some(attacker()));
        for _ in 0..10 {
            level.step_actors(None);
        }
        let x = level.actor(id).unwrap().position().x;
        assert_eq!(x > 10., falls, "x = {x}");
    }
}

#[test]
fn corpses_slide_through_bodies_under_boom_rules() {
    for (rules, passes) in
        [(CompatLevel::Doom19, false), (CompatLevel::Boom, true)]
    {
        let (mut level, id) = room(point(0., 0.), false);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.add_test_monster(point(48., 0.), ZOMBIEMAN);
        let actor = level.actor_mut(id).unwrap();
        actor.flags.solid = false;
        actor.momentum[0] = 10.;
        for _ in 0..30 {
            level.step_actors(None);
        }
        let x = level.actor(id).unwrap().position().x;
        assert_eq!(x > 48., passes, "x = {x}");
    }
}

#[test]
fn small_killing_hits_from_far_below_may_throw_the_actor_forward() {
    let mut directions = Vec::new();
    for draws in 0..8 {
        let (mut level, id) = room(point(0., 0.), false);
        assert!(level.set_actor_pose(id, point(0., 0.), 100.));
        for _ in 0..draws {
            level.random_mut().byte();
        }
        // 30 damage against a mass of 100: 3.75, or 15 thrown forward.
        level.damage_actor(id, 30, Some(attacker()));
        directions.push(momentum(&level, id)[0]);
    }
    assert!(directions.contains(&3.75));
    assert!(directions.contains(&-15.));
    assert!(directions.iter().all(|x| [3.75, -15.].contains(x)));
}

#[test]
fn actors_rest_on_the_highest_floor_their_radius_reaches() {
    // The zombieman's centre is over the lower floor; its radius reaches
    // the step at x = 10.
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
        (point(10., -512.), point(10., 512.), Some(0), Some(1), 0),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(0., 256.), (16., 256.)],
        &lines,
        point(-300., 0.),
    );
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    assert!(level.set_actor_pose(id, point(0., 0.), 16.));
    for _ in 0..10 {
        level.step_actors(None);
    }
    let zombieman = level.actor(id).unwrap();
    assert_eq!(zombieman.feet_z(), 16.);
    assert!(zombieman.grounded());
}

#[test]
fn monster_hits_push_the_player_away_from_the_inflictor() {
    let (mut level, _) = room(point(0., 0.), false);
    let player = SightBody { position: point(0., 100.), ..attacker() };
    let hit = PlayerHit {
        damage: 8,
        rise: None,
        thrusts: true,
        inflictor: attacker(),
        attacker: attacker().position,
    };
    let [x, y] = level.player_thrust(hit, player, 100);
    // 8 damage against the player's mass of 100: 1 unit per tic.
    assert!((x.hypot(y) - 1.).abs() < 1e-9);
    assert!(x > 0. && y > 0.);
}

#[test]
fn floating_monsters_rise_or_sink_toward_a_close_target() {
    let feet_after = |target: SightBody| {
        let (mut level, _) = room(point(400., 400.), false);
        let id = level.add_test_monster(point(0., 0.), CACODEMON);
        assert!(level.set_actor_pose(id, point(0., 0.), 100.));
        level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
        level.move_vertically(id, Some(target));
        level.actor(id).unwrap().feet_z()
    };
    let target =
        |x, feet_z| SightBody { position: point(x, 0.), feet_z, height: 56. };
    assert_eq!(feet_after(target(100., 200.)), 104.);
    assert_eq!(feet_after(target(100., 0.)), 96.);
    // Farther than three times the height difference: no change.
    assert_eq!(feet_after(target(400., 200.)), 100.);
}

#[test]
fn killed_flyers_fall_to_the_floor_but_lost_souls_do_not() {
    for (kind, falls) in [(CACODEMON, true), (LOST_SOUL, false)] {
        let (mut level, _) = room(point(400., 400.), false);
        let id = level.add_test_monster(point(0., 0.), kind);
        level.set_actor_pose(id, point(0., 0.), 100.);
        level.actor_mut(id).unwrap().grounded = false;
        level.step_actors(None);
        assert_eq!(level.actor(id).unwrap().feet_z(), 100.);
        level.damage_actor(id, 400, None);
        // The lost soul is gone after its last state.
        for _ in 0..if falls { 40 } else { 5 } {
            level.step_actors(None);
        }
        let feet_z = level.actor(id).unwrap().feet_z();
        assert_eq!(feet_z, if falls { 0. } else { 100. });
    }
}

#[test]
fn a_ceiling_never_pushes_a_floating_monster_through_the_floor() {
    let (mut level, _) = room(point(-200., 0.), false);
    let id = level.add_test_monster(point(0., 0.), CACODEMON);
    level.set_actor_pose(id, point(0., 0.), 100.);
    let sector = level.sector_id(0).unwrap();
    for ceiling in (8..=200).rev() {
        let ceiling = f64::from(ceiling) + 0.5;
        level.sector_mut(sector).unwrap().ceiling_height = ceiling;
        level.step_actors(None);
        let feet_z = level.actor(id).unwrap().feet_z();
        assert!(feet_z >= 0., "{ceiling}: {feet_z}");
    }
}

#[test]
fn an_actor_slides_far_on_ice_unless_it_flies() {
    let (mut level, id) = room(point(0., 0.), false);
    level.set_test_friction(150.);
    let flyer = level.add_test_monster(point(0., 200.), CACODEMON);
    for id in [id, flyer] {
        level.actor_mut(id).unwrap().momentum = [1., 0., 0.];
    }
    level.step_actors(None);
    assert_eq!(momentum(&level, id)[0], 62463. / 65536.);
    assert_eq!(momentum(&level, flyer)[0], 0.90625);
}

/// The momentum of a zombieman that slides east at 10 and north at 4 units
/// per tic into `lines` on the floor a line of `length` makes.
fn slide_into(back: Option<usize>, flags: u32, length: f64) -> [f64; 2] {
    let wall = (point(128., -64.), point(128., 64.), Some(0), back, flags);
    let mut level =
        RuntimeLevel::test_level(&[(0., 256.)], &[wall], point(-300., 0.));
    let id = level.add_test_monster(point(100., 0.), ZOMBIEMAN);
    level.set_test_friction(length);
    level.actor_mut(id).unwrap().momentum = [10., 4., 0.];
    level.step_actors(None);
    let [x, y, _] = momentum(&level, id);
    [x, y]
}

#[test]
fn an_actor_on_ice_bounces_off_a_wall_but_not_a_blocking_line() {
    let kept = 62463. / 65536.;
    assert_eq!(slide_into(None, 0, 150.), [-5. * kept, 4. * kept]);
    assert_eq!(slide_into(Some(0), 1, 150.), [0., 0.]);
    assert_eq!(slide_into(None, 0, 60.), [0., 0.]);
}
