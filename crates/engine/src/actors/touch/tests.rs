use super::*;
use redlink_definitions::actors::ActorFlags;

const ZOMBIEMAN: u16 = 3004;
const BARREL: u16 = 2035;
const LOST_SOUL: u16 = 3006;
const PAIN_ELEMENTAL: u16 = 71;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room 128 units high with a touchy `kind` at the origin.
fn room(kind: u16) -> (RuntimeLevel, ActorId) {
    let (a, b) = (point(-512., -512.), point(512., -512.));
    let (c, d) = (point(512., 512.), point(-512., 512.));
    let walls = [(a, b), (b, c), (c, d), (d, a)]
        .map(|(start, end)| (start, end, Some(0), None, 0));
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &walls, point(-300., 0.));
    let id = level.add_test_monster(point(0., 0.), kind);
    level.actor_mut(id).unwrap().flags.touchy = true;
    (level, id)
}

fn lives(level: &RuntimeLevel, id: ActorId) -> bool {
    level.actor(id).is_some_and(RuntimeActor::is_alive)
}

/// Pushes a `kind` from 60 units away into the thing at the origin.
fn run_into(level: &mut RuntimeLevel, kind: u16) -> ActorId {
    let id = level.add_test_monster(point(-60., 0.), kind);
    for _ in 0..4 {
        level.actor_mut(id).unwrap().momentum = [20., 0., 0.];
        level.move_horizontally(id, None);
    }
    id
}

#[test]
fn a_barrel_arms_itself_at_rest_and_dies_at_a_touch() {
    let (mut level, barrel) = room(BARREL);
    run_into(&mut level, ZOMBIEMAN);
    assert!(lives(&level, barrel));

    let (mut level, barrel) = room(BARREL);
    level.step_actors(None);
    assert!(level.actor(barrel).unwrap().armed);
    run_into(&mut level, ZOMBIEMAN);
    assert!(!lives(&level, barrel));
}

#[test]
fn things_without_the_flag_do_not_care() {
    let (mut level, barrel) = room(BARREL);
    level.actor_mut(barrel).unwrap().flags.touchy = false;
    level.step_actors(None);
    assert!(!level.actor(barrel).unwrap().armed);
    run_into(&mut level, ZOMBIEMAN);
    assert!(lives(&level, barrel));
}

#[test]
fn monsters_are_always_ready_but_spare_their_own_kind() {
    for (touchy, toucher, survives) in [
        (ZOMBIEMAN, BARREL, false),
        (ZOMBIEMAN, ZOMBIEMAN, true),
        (LOST_SOUL, PAIN_ELEMENTAL, true),
        (PAIN_ELEMENTAL, LOST_SOUL, true),
        (LOST_SOUL, ZOMBIEMAN, false),
    ] {
        let (mut level, id) = room(touchy);
        run_into(&mut level, toucher);
        assert_eq!(lives(&level, id), survives, "{touchy} by {toucher}");
    }
}

#[test]
fn the_player_and_only_solid_things_set_it_off() {
    let (mut level, barrel) = room(BARREL);
    level.step_actors(None);
    let ghost = level.add_test_monster(point(-60., 0.), ZOMBIEMAN);
    level.actor_mut(ghost).unwrap().flags = ActorFlags::default();
    level.touch_by_actor(ghost, point(0., 0.), None);
    assert!(lives(&level, barrel));

    let body = |feet_z| SightBody {
        position: point(-60., 0.),
        feet_z,
        height: PLAYER_HEIGHT,
    };
    // Past its side, over it, and into it.
    level.touch_by_player(point(-26., 0.), body(0.));
    level.touch_by_player(point(0., 0.), body(43.));
    assert!(lives(&level, barrel));
    level.touch_by_player(point(-25., 0.), body(0.));
    assert!(!lives(&level, barrel));
}

#[test]
fn an_armed_thing_dies_when_it_falls_to_the_floor() {
    for armed in [false, true] {
        let (mut level, barrel) = room(BARREL);
        let actor = level.actor_mut(barrel).unwrap();
        (actor.feet_z, actor.grounded, actor.armed) = (40., false, armed);
        for _ in 0..20 {
            level.step_actors(None);
        }
        assert_eq!(lives(&level, barrel), !armed);
    }
}

#[test]
fn a_ceiling_without_room_kills_it_at_once() {
    let (mut level, barrel) = room(BARREL);
    level.step_actors(None);
    let sector = level.sector_id(0).unwrap();
    for (height, survives) in [(42., true), (41., false)] {
        level.sector_mut(sector).unwrap().ceiling_height = height;
        level.crush_corpses(sector);
        assert_eq!(lives(&level, barrel), survives);
    }
}
