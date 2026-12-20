use super::approx_distance;
use crate::level::runtime::{
    ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::actors::ActionFunction;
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
fn map_monsters_face_their_angle_rounded_down_to_45_degrees() {
    for (map_angle, facing) in [
        (0, 0),
        (44, 0),
        (100, 90),
        (359, 315),
        (405, 45),
        (-44, 0),
        (-90, 270),
    ] {
        let (mut level, _) = room_with_zombieman();
        let thing = level.add_test_thing(
            MapPoint { x: 0.0, y: 200.0 },
            0.0,
            ZOMBIEMAN,
            0,
        );
        let mut thing = *level.thing(thing).unwrap();
        thing.angle_degrees = u16::from_ne_bytes(i16::to_ne_bytes(map_angle));
        let definition = crate::doom_monster_definition(ZOMBIEMAN).unwrap();
        let id = level.spawn_map_monster(&thing, definition).unwrap();
        assert_eq!(level.actor(id).unwrap().angle_degrees(), facing);
    }
}

#[test]
fn approximate_distance_follows_the_classic_octagon() {
    assert!((approx_distance(3.0, -4.0) - 5.5).abs() < f64::EPSILON);
    assert!((approx_distance(-64.0, 0.0) - 64.0).abs() < f64::EPSILON);
}

#[test]
fn hoof_metal_and_spider_steps_emit_their_actor_position_cues() {
    let (mut level, id) = room_with_zombieman();
    let position = level.actor(id).unwrap().position();
    for (action, lump) in [
        (ActionFunction::Hoof, "DSHOOF"),
        (ActionFunction::Metal, "DSMETAL"),
        (ActionFunction::BabyMetal, "DSBSPWLK"),
    ] {
        level.call_action(id, action, None);
        let sounds: Vec<_> = level.take_sound_events().collect();
        assert_eq!(sounds.len(), 1);
        assert_eq!(
            sounds[0].effect,
            redlink_definitions::SoundEffect::Monster(lump)
        );
        assert_eq!(sounds[0].position, Some(position));
    }
}
