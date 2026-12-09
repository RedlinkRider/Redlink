use super::super::super::{MapPoint, RuntimeLevel, SightBody, SkillLevel};
use super::super::ActorId;

const ZOMBIEMAN: u16 = 3004;
/// Long enough for a corpse to lie 12 seconds and then win its chance.
const WAIT_TICS: u32 = 35 * 300;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// A killed zombieman at the origin of an open room on `skill`.
fn corpse_room(skill: SkillLevel) -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    level.skill = skill;
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    level.damage_actor(id, 20, None);
    (level, id)
}

/// Steps the level until a living zombieman stands again, returning the
/// tics it took.
fn wait_for_rise(
    level: &mut RuntimeLevel,
    player: Option<SightBody>,
) -> Option<u32> {
    (1..=WAIT_TICS).find(|_| {
        level.step_actors(player);
        level.actors().any(|actor| actor.is_alive())
    })
}

#[test]
fn nightmare_corpses_rise_at_their_map_spot_after_12_seconds() {
    let (mut level, corpse) = corpse_room(SkillLevel::Nightmare);
    let tics = wait_for_rise(&mut level, None).unwrap();
    assert!(tics > 12 * 35);
    assert!(level.actor(corpse).is_none());
    let monster = level.actors().find(|actor| actor.is_alive()).unwrap();
    assert_eq!(monster.position(), point(0., 0.));
    assert_eq!(monster.health(), 20);
    assert_eq!(monster.reaction_time, 18);
    assert_eq!(level.kill_totals(), (1, 1));
}

#[test]
fn corpses_stay_dead_below_nightmare() {
    let (mut level, corpse) = corpse_room(SkillLevel::Hard);
    assert_eq!(wait_for_rise(&mut level, None), None);
    assert!(level.actor(corpse).is_some());
}

#[test]
fn a_corpse_does_not_rise_under_the_player() {
    let (mut level, _) = corpse_room(SkillLevel::Nightmare);
    let player =
        SightBody { position: point(10., 0.), feet_z: 0., height: 56. };
    assert_eq!(wait_for_rise(&mut level, Some(player)), None);
}
