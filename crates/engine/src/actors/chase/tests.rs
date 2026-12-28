use super::{MoveBlocked, turn_toward};
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::TWO_SIDED;
use crate::level::{ActorId, MapPoint, MoveDirection, RuntimeLevel, SightBody};
use redlink_definitions::GameDefinitions;
use redlink_definitions::actors::{ActorFlags, StateLabel};

const ZOMBIEMAN: u16 = 3004;
const CACODEMON: u16 = 3005;
const BLOCK_MONSTERS: u32 = 0x0002;
const BLOCK_LAND_MONSTERS: u32 = 0x1000;
const BLOCK_PLAYERS: u32 = 0x2000;

/// An open room with a zombieman at the origin facing east and, when
/// `divider` is set, a two-sided line with those flags at `x = 128`.
fn room(divider: Option<u32>) -> (RuntimeLevel, ActorId) {
    let point = |x, y| MapPoint { x, y };
    let mut lines = vec![
        (point(-512.0, -512.0), point(512.0, -512.0), Some(0), None, 0),
        (point(512.0, -512.0), point(512.0, 512.0), Some(0), None, 0),
        (point(512.0, 512.0), point(-512.0, 512.0), Some(0), None, 0),
        (point(-512.0, 512.0), point(-512.0, -512.0), Some(0), None, 0),
    ];
    if let Some(flags) = divider {
        lines.push((
            point(128.0, -512.0),
            point(128.0, 512.0),
            Some(0),
            Some(0),
            flags,
        ));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0.0, 128.0)], &lines, point(0.0, 0.0));
    let thing = level.add_test_thing(point(0.0, 0.0), 0.0, ZOMBIEMAN, 0);
    let thing = *level.thing(thing).unwrap();
    let definition = GameDefinitions::builtin().map_actor(ZOMBIEMAN).unwrap();
    let id = level.spawn_map_monster(&thing, definition).unwrap();
    (level, id)
}

const PLAYER: SightBody = SightBody {
    position: MapPoint { x: 400.0, y: 0.0 },
    feet_z: 0.0,
    height: 56.0,
};

fn run(level: &mut RuntimeLevel, player: Option<SightBody>, tics: u32) {
    for _ in 0..tics {
        level.step_actors(player);
    }
}

fn distance_to_player(level: &RuntimeLevel, id: ActorId) -> f64 {
    let position = level.actor(id).unwrap().position();
    (position.x - PLAYER.position.x).hypot(position.y - PLAYER.position.y)
}

#[test]
fn a_woken_monster_walks_up_to_the_player_without_overlapping_it() {
    let (mut level, id) = room(None);
    run(&mut level, Some(PLAYER), 20);
    let woken = distance_to_player(&level, id);
    run(&mut level, Some(PLAYER), 200);
    let closer = distance_to_player(&level, id);
    assert!(closer < woken - 100.0, "{woken} -> {closer}");
    run(&mut level, Some(PLAYER), 400);
    assert!(distance_to_player(&level, id) >= 20.0 + 16.0);
}

#[test]
fn monster_blocking_lines_stop_monsters_only() {
    let (mut level, id) = room(Some(TWO_SIDED | BLOCK_MONSTERS));
    run(&mut level, Some(PLAYER), 600);
    let actor = level.actor(id).unwrap();
    assert!(actor.position().x + actor.radius() <= 128.0);
    assert_eq!(actor.state().unwrap().label().unwrap(), StateLabel::See);

    let (mut level, id) = room(Some(TWO_SIDED));
    run(&mut level, Some(PLAYER), 600);
    assert!(level.actor(id).unwrap().position().x > 128.0);
}

#[test]
fn lines_can_block_only_monsters_that_walk() {
    for (flag, floats, passes) in [
        (BLOCK_LAND_MONSTERS, false, false),
        (BLOCK_LAND_MONSTERS, true, true),
        (BLOCK_PLAYERS, false, true),
    ] {
        let (level, id) = room(Some(TWO_SIDED | flag));
        let actor = level.actor(id).unwrap();
        let flags = ActorFlags { float: floats, ..actor.flags() };
        let across = MapPoint { x: 120.0, y: 0.0 };
        let step = level.try_move(actor, across, flags, None);
        assert_eq!(step.is_ok(), passes, "{flag} {floats}");
    }
}

#[test]
fn without_a_live_player_a_chasing_monster_returns_to_spawn() {
    let (mut level, id) = room(None);
    run(&mut level, Some(PLAYER), 20);
    assert_eq!(
        level.actor(id).unwrap().state().unwrap().label().unwrap(),
        StateLabel::See
    );
    run(&mut level, None, 10);
    assert_eq!(
        level.actor(id).unwrap().state().unwrap().label().unwrap(),
        StateLabel::Spawn
    );
}

#[test]
fn monsters_turn_45_degrees_per_chase_toward_their_direction() {
    assert_eq!(turn_toward(0, MoveDirection::East), 0);
    assert_eq!(turn_toward(0, MoveDirection::North), 45);
    assert_eq!(turn_toward(90, MoveDirection::East), 45);
    assert_eq!(turn_toward(0, MoveDirection::West), 45);
    assert_eq!(turn_toward(30, MoveDirection::SouthEast), 315);
    assert_eq!(MoveDirection::NorthEast.opposite(), MoveDirection::SouthWest);
    assert_eq!(MoveDirection::SouthEast.opposite(), MoveDirection::NorthWest);
}

#[test]
fn interpolated_poses_run_from_the_previous_tic_to_the_current_one() {
    let (mut level, id) = room(None);
    let mut previous = level.actor(id).unwrap().position();
    for _ in 0..40 {
        level.step_actors(Some(PLAYER));
        let actor = level.actor(id).unwrap();
        assert_eq!(actor.interpolated_pose(0.0).0, previous);
        assert_eq!(actor.interpolated_pose(1.0).0, actor.position());
        previous = actor.position();
    }
    let actor = level.actor(id).unwrap();
    assert!(actor.position().x > 0.0);
    let (start, end) = (actor.interpolated_pose(0.0).0, actor.position());
    let halfway = actor.interpolated_pose(0.5).0;
    assert!((halfway.x - (start.x + end.x) / 2.0).abs() < 1e-9);
}

#[test]
fn floating_monsters_rise_over_ledges_too_high_to_step() {
    // A ledge 64 units up beyond x = 128, with the player on it.
    let point = |x, y| MapPoint { x, y };
    let lines = [
        (point(-512.0, -512.0), point(512.0, -512.0), Some(0), None, 0),
        (point(512.0, -512.0), point(512.0, 512.0), Some(1), None, 0),
        (point(512.0, 512.0), point(-512.0, 512.0), Some(0), None, 0),
        (point(-512.0, 512.0), point(-512.0, -512.0), Some(0), None, 0),
        (
            point(128.0, -512.0),
            point(128.0, 512.0),
            Some(0),
            Some(1),
            TWO_SIDED,
        ),
    ];
    let player = SightBody { feet_z: 64.0, ..PLAYER };
    let reached = |type_id| {
        let mut level = RuntimeLevel::test_level(
            &[(0.0, 256.0), (64.0, 256.0)],
            &lines,
            point(0.0, 0.0),
        );
        let id = level.add_test_monster(point(0.0, 0.0), type_id);
        run(&mut level, Some(player), 400);
        let monster = level.actor(id).unwrap();
        (monster.position().x > 128.0, monster.feet_z() >= 64.0)
    };
    assert_eq!(reached(CACODEMON), (true, true));
    assert_eq!(reached(ZOMBIEMAN), (false, false));
}

#[test]
fn a_flying_monster_stops_over_the_player_unless_things_have_heights() {
    let (mut level, _) = room(None);
    let id = level.add_test_monster(MapPoint { x: 300., y: 0. }, CACODEMON);
    level.actor_mut(id).unwrap().feet_z = 64.0;
    let mut blocked = |infinitely_tall, x| {
        level.set_infinitely_tall_things(infinitely_tall);
        let actor = level.actor(id).unwrap();
        let to = MapPoint { x, y: 0.0 };
        level.try_move(actor, to, actor.flags(), Some(PLAYER)).is_err()
    };
    // Their radii are 31 and 16.
    assert!(!blocked(true, 353.0));
    assert!(blocked(true, 354.0));
    assert!(!blocked(false, 354.0));
}

/// How far the zombieman gets toward the east, and its momentum, by one step
/// on the floor a line of `length` makes.
fn step_on(length: f64) -> [f64; 2] {
    let (mut level, id) = room(None);
    level.set_test_friction(length);
    level.actor_mut(id).unwrap().move_direction = Some(MoveDirection::East);
    assert!(level.move_actor(id, None));
    let actor = level.actor(id).unwrap();
    [actor.position().x, actor.momentum[0]]
}

#[test]
fn mud_shortens_a_step_and_ice_turns_it_into_momentum() {
    assert_eq!(step_on(60.), [4., 0.]);
    let push = 8. / 4. * 1048. / 2048.;
    assert_eq!(step_on(150.), [0., push]);
}

#[test]
fn the_first_line_no_monster_passes_or_the_last_that_narrows_is_in_the_way() {
    let point = |x, y| MapPoint { x, y };
    let line = |x, back| (point(x, -64.), point(x, 64.), Some(0), back, 0);
    let lines = [
        line(0., None),
        line(8., Some(1)),
        line(16., Some(2)),
        line(24., None),
    ];
    let level = RuntimeLevel::test_level(
        &[(0., 128.), (8., 128.), (0., 0.)],
        &lines,
        point(0., 0.),
    );
    let in_the_way = |touched: &[usize]| {
        level.line_in_the_way(point(0., 0.), touched, false)
    };
    assert_eq!(in_the_way(&[]), None);
    assert_eq!(in_the_way(&[1]), Some(1));
    assert_eq!(in_the_way(&[1, 2]), Some(2));
    assert_eq!(in_the_way(&[2, 1]), Some(1));
    assert_eq!(in_the_way(&[1, 3, 2, 0]), Some(3));
}

#[test]
fn boom_monsters_seldom_stop_at_a_door_whose_track_is_in_the_way() {
    const DOOR: usize = 4;
    let stops = |compat, line| {
        let (mut level, id) = room(Some(TWO_SIDED));
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        level.set_test_line_special(DOOR, 1);
        let step = |_: &i32| {
            let blocked =
                MoveBlocked { lines: vec![DOOR], line, float_floor: None };
            level.blocked_step(id, blocked, false)
        };
        (0..1000).filter(step).count()
    };
    assert_eq!(stops(CompatLevel::Doom19, Some(0)), 1000);
    // 26 of 256 random bytes are for the other choice.
    assert!((60..150).contains(&stops(CompatLevel::Boom, Some(0))));
    assert!((850..940).contains(&stops(CompatLevel::Boom, Some(DOOR))));
}
