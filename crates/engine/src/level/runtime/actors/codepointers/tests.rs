use super::approx_distance;
use crate::level::runtime::{
    ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::actors::StateLabel;

const ZOMBIEMAN: u16 = 3004;

/// One open room with a zombieman at the origin facing east.
fn room_with_zombieman() -> (RuntimeLevel, ActorId) {
    let point = |x, y| MapPoint { x, y };
    let mut level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &[
            (point(-512.0, -512.0), point(512.0, -512.0), Some(0), None, 0),
            (point(512.0, -512.0), point(512.0, 512.0), Some(0), None, 0),
            (point(512.0, 512.0), point(-512.0, 512.0), Some(0), None, 0),
            (point(-512.0, 512.0), point(-512.0, -512.0), Some(0), None, 0),
        ],
        point(0.0, 0.0),
    );
    let thing = level.add_test_thing(point(0.0, 0.0), 0.0, ZOMBIEMAN, 0);
    let thing = *level.thing(thing).unwrap();
    let definition = crate::doom_monster_definition(ZOMBIEMAN).unwrap();
    let id = level.spawn_map_monster(&thing, definition).unwrap();
    (level, id)
}

fn player_at(x: f64, y: f64) -> SightBody {
    SightBody { position: MapPoint { x, y }, feet_z: 0.0, height: 56.0 }
}

fn run(level: &mut RuntimeLevel, player: Option<SightBody>, tics: u32) {
    for _ in 0..tics {
        level.step_actors(player);
    }
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label()
}

#[test]
fn a_player_in_front_wakes_the_monster_at_its_next_look() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, Some(player_at(256.0, 128.0)), 10);
    assert_eq!(label(&level, id), StateLabel::See);
    assert_eq!(level.actor(id).unwrap().target(), Some(ActorTarget::Player));
}

#[test]
fn a_player_behind_is_noticed_only_within_melee_range() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, Some(player_at(-256.0, 0.0)), 100);
    assert_eq!(label(&level, id), StateLabel::Spawn);
    assert_eq!(level.actor(id).unwrap().target(), None);
    run(&mut level, Some(player_at(-48.0, 0.0)), 20);
    assert_eq!(label(&level, id), StateLabel::See);
}

#[test]
fn without_a_live_player_monsters_keep_looking() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, None, 100);
    assert_eq!(label(&level, id), StateLabel::Spawn);
}

#[test]
fn approximate_distance_follows_the_classic_octagon() {
    assert!((approx_distance(3.0, -4.0) - 5.5).abs() < f64::EPSILON);
    assert!((approx_distance(-64.0, 0.0) - 64.0).abs() < f64::EPSILON);
}
