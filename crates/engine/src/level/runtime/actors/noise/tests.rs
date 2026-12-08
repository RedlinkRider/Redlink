use crate::level::runtime::{
    ActorId, ActorTarget, MapPoint, RuntimeLevel, RuntimeSectorId, SightBody,
};
use redlink_definitions::actors::StateLabel;

const TWO_SIDED: u32 = 0x0004;
const SOUND_BLOCK: u32 = 0x0040;
const ZOMBIEMAN: u16 = 3004;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// Four sectors in a row joined by two-sided lines with `flags` added, the
/// third one closed like a shut door.
fn row(flags: [u32; 3], closed: bool) -> RuntimeLevel {
    let third_ceiling = if closed { 0. } else { 128. };
    let lines: Vec<_> = (0..3_u8)
        .map(|index| {
            let x = f64::from(index) * 128.;
            let sector = usize::from(index);
            (
                point(x, -64.),
                point(x, 64.),
                Some(sector),
                Some(sector + 1),
                TWO_SIDED | flags[sector],
            )
        })
        .collect();
    RuntimeLevel::test_level(
        &[(0., 128.), (0., 128.), (0., third_ceiling), (0., 128.)],
        &lines,
        point(-64., 0.),
    )
}

fn heard(level: &RuntimeLevel) -> Vec<bool> {
    (0..4)
        .map(|index| {
            level.sector(RuntimeSectorId(index)).unwrap().sound_target
                == Some(ActorTarget::Player)
        })
        .collect()
}

#[test]
fn noise_floods_through_open_lines_and_stops_at_closed_doors() {
    let mut level = row([0; 3], true);
    level.noise_alert(point(-64., 0.));
    assert_eq!(heard(&level), [true, true, false, false]);
}

#[test]
fn noise_crosses_one_sound_blocking_line_but_not_a_second() {
    let mut level = row([SOUND_BLOCK, 0, SOUND_BLOCK], false);
    level.noise_alert(point(-64., 0.));
    assert_eq!(heard(&level), [true, true, true, false]);
}

/// A monster facing away from the player, with a wall between them when
/// `ambush` is set, so only noise can wake it.
fn monster_facing_away(ambush: bool) -> (RuntimeLevel, ActorId) {
    let mut lines = vec![
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    if ambush {
        lines.push((point(-128., -64.), point(-128., 64.), Some(0), None, 0));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    level.actors.get_mut(id).unwrap().ambush = ambush;
    (level, id)
}

fn wakes(level: &mut RuntimeLevel, id: ActorId) -> bool {
    let player =
        SightBody { position: point(-300., 0.), feet_z: 0., height: 56. };
    for _ in 0..35 {
        level.step_actors(Some(player));
    }
    level.actor(id).unwrap().state().unwrap().label() == StateLabel::See
}

#[test]
fn monsters_wake_when_they_hear_the_player() {
    let (mut level, id) = monster_facing_away(false);
    assert!(!wakes(&mut level, id));
    level.noise_alert(point(-300., 0.));
    assert!(wakes(&mut level, id));
}

#[test]
fn ambushing_monsters_ignore_noise_from_a_player_they_cannot_see() {
    let (mut level, id) = monster_facing_away(true);
    level.noise_alert(point(-300., 0.));
    assert!(!wakes(&mut level, id));
}
