use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::TWO_SIDED;
use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::ActorClass;

const ZOMBIEMAN: u16 = 3004;
const IMP: u16 = 3001;
const TELEPORTER_LINE: usize = 4;
const DESTINATION: MapPoint = MapPoint { x: -300.0, y: 300.0 };

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room, tagged 1, with a two-sided teleporter line of `special`
/// across `x = 128` whose front faces west, a teleport destination facing
/// north at [`DESTINATION`] and a zombieman just west of the line.
fn room(special: i32) -> (RuntimeLevel, ActorId) {
    let mut level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &[
            (point(-512., -512.), point(512., -512.), Some(0), None, 0),
            (point(512., -512.), point(512., 512.), Some(0), None, 0),
            (point(512., 512.), point(-512., 512.), Some(0), None, 0),
            (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
            (point(128., 512.), point(128., -512.), Some(0), Some(0), 0),
        ],
        point(0., -400.),
    );
    level.set_test_line_flags(TELEPORTER_LINE, TWO_SIDED);
    level.set_test_line_special(TELEPORTER_LINE, special);
    level.set_test_line_tag(TELEPORTER_LINE, 1);
    level.set_test_sector_tag(0, 1);
    level.set_test_teleport_destination(DESTINATION, 100);
    let id = level.add_test_monster(point(110., 0.), ZOMBIEMAN);
    (level, id)
}

/// Pushes the actor `east` units per tic and steps every actor once.
fn slide(level: &mut RuntimeLevel, id: ActorId, east: f64) {
    level.actor_mut(id).unwrap().momentum = [east, 0.0, 0.0];
    level.step_actors(None);
}

fn position(level: &RuntimeLevel, id: ActorId) -> MapPoint {
    level.actor(id).unwrap().position()
}

#[test]
fn a_monster_crossing_a_teleporter_line_lands_at_the_destination() {
    let (mut level, id) = room(39);
    slide(&mut level, id, 30.);
    let actor = level.actor(id).unwrap();
    assert_eq!(actor.position(), DESTINATION);
    assert_eq!(actor.feet_z(), 0.);
    assert_eq!(actor.angle_degrees(), 90);
    assert_eq!(actor.interpolated_pose(0.0).0, DESTINATION);
    assert!(!level.line(TELEPORTER_LINE).unwrap().special.is_special());
}

#[test]
fn monster_only_and_repeatable_teleporters_take_monsters_too() {
    for special in [97, 125, 126] {
        let (mut level, id) = room(special);
        slide(&mut level, id, 30.);
        assert_eq!(position(&level, id), DESTINATION, "special {special}");
    }
}

#[test]
fn crossing_from_the_back_does_not_teleport_but_uses_up_the_line() {
    let (mut level, _) = room(39);
    let id = level.add_test_monster(point(150., 200.), ZOMBIEMAN);
    slide(&mut level, id, -30.);
    assert_eq!(position(&level, id), point(120., 200.));
    assert!(!level.line(TELEPORTER_LINE).unwrap().special.is_special());
}

#[test]
fn only_shootable_actors_at_the_destination_block_a_monster_teleport() {
    let (mut level, id) = room(97);
    let blocker = level.add_test_monster(point(-280., 280.), IMP);
    slide(&mut level, id, 30.);
    assert_eq!(position(&level, id), point(140., 0.));
    level.damage_actor(blocker, 1000, None);
    slide(&mut level, id, -30.);
    slide(&mut level, id, 30.);
    assert_eq!(position(&level, id), DESTINATION);
}

#[test]
fn the_player_at_the_destination_blocks_a_monster_teleport() {
    let (mut level, id) = room(39);
    level.actor_mut(id).unwrap().momentum = [30.0, 0.0, 0.0];
    let player =
        SightBody { position: point(-300., 320.), feet_z: 0., height: 56. };
    level.step_actors(Some(player));
    assert_eq!(position(&level, id), point(140., 0.));
}

#[test]
fn a_chasing_monster_walks_into_a_teleporter() {
    let (mut level, id) = room(97);
    let player =
        SightBody { position: point(400., 0.), feet_z: 0., height: 56. };
    for _ in 0..350 {
        level.step_actors(Some(player));
        if position(&level, id) == DESTINATION {
            return;
        }
    }
    panic!("never teleported: {:?}", position(&level, id));
}

#[test]
fn a_teleporting_monster_leaves_fog_behind_and_20_units_ahead_of_it() {
    let (mut level, id) = room(39);
    slide(&mut level, id, 30.);
    assert_eq!(position(&level, id), DESTINATION);
    let fogs: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                state.definition().class == ActorClass::TeleportFog
            })
        })
        .map(|fog| fog.position())
        .collect();
    let [behind, ahead] = fogs[..] else { panic!("{fogs:?}") };
    assert!(behind.x > 128. && behind.y == 0.);
    assert!((ahead.x - DESTINATION.x).abs() < 1e-9);
    assert!((ahead.y - (DESTINATION.y + 20.)).abs() < 1e-9);
}

/// [`room`] under Boom rules.
fn boom_room(special: i32) -> (RuntimeLevel, ActorId) {
    let (mut level, id) = room(0);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(TELEPORTER_LINE, special);
    (level, id)
}

#[test]
fn a_silently_teleported_monster_keeps_its_height_and_momentum() {
    let (mut level, id) = boom_room(269);
    level.set_actor_pose(id, point(110., 0.), 40.);
    level.actor_mut(id).unwrap().angle_degrees = 350;
    slide(&mut level, id, 30.);
    let actor = level.actor(id).unwrap();
    assert_eq!(actor.position(), DESTINATION);
    // The line runs south and the destination faces north, so Boom turns
    // the body by a quarter to the right.
    assert_eq!(actor.angle_degrees(), 260);
    let [x, y, _] = actor.momentum;
    assert!(x.abs() < 1e-9 && (y + 30.).abs() < 1e-9, "{x} {y}");
    assert!(actor.feet_z() > 30.);
    assert_eq!(level.actors().count(), 1);
    assert_eq!(level.take_sound_events().count(), 0);
    let line = level.line(TELEPORTER_LINE).unwrap();
    assert_eq!(line.special.raw, 269);
}

#[test]
fn a_blocked_monster_leaves_a_once_only_boom_teleporter_for_later() {
    let (mut level, id) = boom_room(268);
    level.add_test_monster(point(-280., 280.), IMP);
    slide(&mut level, id, 30.);
    assert_eq!(position(&level, id), point(140., 0.));
    let line = level.line(TELEPORTER_LINE).unwrap();
    assert_eq!(line.special.raw, 268);
}

#[test]
fn a_monster_teleported_line_to_line_lands_on_the_other_line() {
    let (mut level, _) = boom_room(0);
    // The wall in the west, given a back, runs south like the teleporter.
    let exit = 3;
    level.set_test_line_tag(exit, 1);
    level.set_test_line_back(exit, 0);
    for (special, lands_at, angle) in [(267, -200., 270), (265, 200., 90)] {
        level.set_test_line_special(TELEPORTER_LINE, special);
        let id = level.add_test_monster(point(110., 200.), ZOMBIEMAN);
        level.actor_mut(id).unwrap().angle_degrees = 90;
        slide(&mut level, id, 30.);
        let actor = level.actor(id).unwrap();
        assert!((actor.position().x + 512.).abs() < 0.001, "{special}");
        assert!((actor.position().y - lands_at).abs() < 0.001, "{special}");
        assert_eq!(actor.angle_degrees(), angle);
        // The drawn movement ends on the line and began as far before it.
        let (drawn, _) = actor.interpolated_pose(0.);
        assert!(((drawn.x + 512.).abs() - 30.).abs() < 0.001, "{special}");
        level.remove_actor(id);
    }
}
