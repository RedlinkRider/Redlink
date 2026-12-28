use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{DOOR, ROOM_B, corridor, p};
use redlink_definitions::{CompatOption, CompatOptions};

const ZOMBIEMAN: u16 = 3004;
const BARREL: u16 = 2035;
const TICS: usize = 300;

/// The corridor with everything east of x = 0 lowered by 64.
fn ledge(rules: CompatLevel, options: CompatOptions) -> RuntimeLevel {
    let mut room = corridor(128., p(-100., 0.), &[]);
    room.set_test_profile(
        CompatibilityProfile::new(GameFamily::Doom, rules)
            .with_options(options),
    );
    set_east_floor(&mut room, -64.);
    room
}

fn set_east_floor(level: &mut RuntimeLevel, floor: f64) {
    for sector in [DOOR, ROOM_B] {
        level.set_test_planes(sector, (floor, 128.));
    }
}

/// A corpse that a last push has moved to `x`.
fn corpse_at(level: &mut RuntimeLevel, x: f64) -> ActorId {
    let id = level.add_test_monster(p(x - 4., 0.), ZOMBIEMAN);
    level.damage_actor(id, 20, None);
    level.set_actor_pose(id, p(x, 0.), 0.);
    level.actor_mut(id).unwrap().grounded = true;
    id
}

fn run(level: &mut RuntimeLevel) {
    for _ in 0..TICS {
        level.step_actors(None);
    }
}

#[test]
fn corpses_tip_over_ledges_from_mbf_on() {
    let falls_off = CompatOptions::default().with(CompatOption::Falloff, true);
    for (rules, options, tips) in [
        (CompatLevel::Doom19, CompatOptions::default(), false),
        (CompatLevel::Boom, CompatOptions::default(), false),
        (CompatLevel::Mbf, CompatOptions::default(), true),
        (CompatLevel::Mbf, falls_off, false),
        (CompatLevel::Mbf21, CompatOptions::default(), true),
    ] {
        let mut level = ledge(rules, options);
        let id = corpse_at(&mut level, 10.);
        run(&mut level);
        let corpse = level.actor(id).unwrap();
        let fell = corpse.feet_z == -64.;
        assert_eq!(fell, tips, "{rules:?} {:?}", corpse.position());
        assert_eq!(corpse.position().x > 10., tips, "{rules:?}");
        let rests = Balance::default();
        assert_eq!(corpse.balance, rests, "{rules:?} at rest");
    }
}

#[test]
fn a_corpse_stays_when_the_ledge_holds_its_middle() {
    let mut level = ledge(CompatLevel::Mbf, CompatOptions::default());
    let id = corpse_at(&mut level, -10.);
    run(&mut level);
    let corpse = level.actor(id).unwrap();
    assert_eq!((corpse.position(), corpse.feet_z), (p(-10., 0.), 0.));
}

#[test]
fn a_barrel_stays_where_the_map_puts_it_until_pushed() {
    let mut level = ledge(CompatLevel::Mbf, CompatOptions::default());
    let id = level.add_test_monster(p(4., 0.), BARREL);
    let barrel = level.actor_mut(id).unwrap();
    (barrel.feet_z, barrel.grounded) = (0., true);
    run(&mut level);
    assert_eq!(level.actor(id).unwrap().position(), p(4., 0.));

    // Too weak to carry it past the ledge.
    level.actor_mut(id).unwrap().momentum = [0.3, 0., 0.];
    run(&mut level);
    assert_eq!(level.actor(id).unwrap().feet_z, -64.);
}

#[test]
fn living_monsters_do_not_tip() {
    let mut level = ledge(CompatLevel::Mbf, CompatOptions::default());
    let id = level.add_test_monster(p(6., 0.), ZOMBIEMAN);
    level.set_actor_pose(id, p(10., 0.), 0.);
    level.actor_mut(id).unwrap().grounded = true;
    level.tip_over_ledge(id);
    assert_eq!(level.actor(id).unwrap().momentum, [0.; 3]);
}

#[test]
fn a_ledge_that_appears_below_a_corpse_tips_it() {
    let mut level = ledge(CompatLevel::Mbf, CompatOptions::default());
    set_east_floor(&mut level, 0.);
    let id = corpse_at(&mut level, 10.);
    run(&mut level);
    assert!(!level.actor(id).unwrap().balance.unsettled);

    set_east_floor(&mut level, -64.);
    level.upset_balance(&[id]);
    level.set_actor_pose(id, p(10., 0.), 0.);
    level.actor_mut(id).unwrap().grounded = true;
    run(&mut level);
    assert_eq!(level.actor(id).unwrap().feet_z, -64.);
}

#[test]
fn the_pull_grows_with_the_lever_and_shrinks_with_the_gear() {
    let level = ledge(CompatLevel::Mbf, CompatOptions::default());
    let line = level.lines().find(|line| line.back.is_some()).unwrap();
    let speed = |lever: f64, mut gear: u8| {
        let [x, y] = pull(line, lever, &mut gear);
        x.hypot(y)
    };
    assert!(speed(2., 6) > speed(1., 6));
    assert_eq!(speed(1., 6), 2. * speed(1., 7));
    let mut gear = 0;
    let [x, y] = pull(line, 1e4, &mut gear);
    assert!(gear > 0 && x.hypot(y) <= 2.);
}
