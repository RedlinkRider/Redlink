use super::super::super::{MapPoint, RuntimeLevel, SightBody};
use super::super::{ActorId, ActorTarget};
use super::splash_damage;
use redlink_definitions::actors::ActorClass;

const CYBERDEMON: u16 = 16;
const IMP: u16 = 3001;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player_at(x: f64, y: f64) -> SightBody {
    SightBody { position: point(x, y), feet_z: 0., height: 56. }
}

/// An open room with a cyberdemon at the origin that targets the player.
fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 256.)], &lines, point(-400., 0.));
    let id = level.add_test_monster(point(0., 0.), CYBERDEMON);
    level.actors.get_mut(id).unwrap().target = Some(ActorTarget::Player);
    (level, id)
}

fn rocket(level: &RuntimeLevel) -> Option<ActorId> {
    level
        .actors()
        .find(|actor| {
            actor.state().map(|state| state.definition().class)
                == Some(ActorClass::Rocket)
        })
        .map(|actor| actor.id())
}

#[test]
fn splash_damage_falls_off_with_distance_to_the_edge() {
    let spot = point(0., 0.);
    assert_eq!(splash_damage(128, spot, point(10., 0.), 20.), Some(128));
    assert_eq!(splash_damage(128, spot, point(100., 60.), 20.), Some(48));
    assert_eq!(splash_damage(128, spot, point(-60., 100.5), 20.), Some(48));
    assert_eq!(splash_damage(128, spot, point(148., 0.), 20.), None);
}

#[test]
fn a_cyberdemon_fires_a_rocket() {
    let (mut level, id) = room();
    assert_eq!(rocket(&level), None);
    level.missile_attack(id, Some(player_at(400., 0.)), ActorClass::Rocket);
    assert!(rocket(&level).is_some());
}

#[test]
fn explosions_hurt_bodies_in_reach_but_not_the_cyberdemon() {
    let (mut level, id) = room();
    let imp = level.add_test_monster(point(0., 70.), IMP);
    let far_imp = level.add_test_monster(point(0., -300.), IMP);
    let player = player_at(100., 0.);
    level.missile_attack(id, Some(player), ActorClass::Rocket);
    let bomb = rocket(&level).unwrap();
    let cyber_health = level.actor(id).unwrap().health();
    level.explode(bomb, Some(player));

    assert_eq!(level.actor(id).unwrap().health(), cyber_health);
    assert!(!level.actor(imp).unwrap().is_alive());
    assert_eq!(level.actor(far_imp).unwrap().health(), 60);
    let spot = level.actor(bomb).unwrap().position();
    let expected = splash_damage(128, spot, player.position, 16.).unwrap();
    assert_eq!(level.take_player_damage(), [expected]);
}
