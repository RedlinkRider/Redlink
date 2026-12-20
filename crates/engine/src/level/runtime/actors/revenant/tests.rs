use super::super::super::{MapPoint, RuntimeLevel, SightBody, SoundOrigin};
use super::super::{ActorId, ActorTarget};
use redlink_definitions::SoundEffect;
use redlink_definitions::actors::ActionFunction;
use redlink_definitions::actors::ActorClass;

const REVENANT: u16 = 66;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player_at(x: f64, y: f64) -> SightBody {
    SightBody { position: point(x, y), feet_z: 0., height: 56. }
}

/// An open room with a revenant at the origin that has fired a tracer at
/// the player at `(400, 0)`. Returns the level and the tracer.
fn fired_tracer() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let revenant = level.add_test_monster(point(0., 0.), REVENANT);
    level.actors.get_mut(revenant).unwrap().target = Some(ActorTarget::Player);
    level.skel_missile(revenant, Some(player_at(400., 0.)));
    let tracer = count(&level, ActorClass::RevenantTracer).pop().unwrap();
    (level, tracer)
}

fn count(level: &RuntimeLevel, class: ActorClass) -> Vec<ActorId> {
    level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| state.definition().class == class)
        })
        .map(|actor| actor.id())
        .collect()
}

fn revenant_level() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let revenant = level.add_test_monster(point(0., 0.), REVENANT);
    (level, revenant)
}

#[test]
fn revenant_swing_requires_target_and_punch_sound_requires_melee_range() {
    let (mut level, revenant) = revenant_level();
    level.call_action(revenant, ActionFunction::SkelWhoosh, None);
    assert!(level.take_sound_events().next().is_none());

    level.actors.get_mut(revenant).unwrap().target = Some(ActorTarget::Player);
    level.call_action(
        revenant,
        ActionFunction::SkelWhoosh,
        Some(player_at(100., 0.)),
    );
    let swing = level.take_sound_events().next().unwrap();
    assert_eq!(swing.effect, SoundEffect::Monster("DSSKESWG"));
    assert_eq!(swing.origin, SoundOrigin::Actor(revenant));

    level.call_action(
        revenant,
        ActionFunction::SkelFist,
        Some(player_at(100., 0.)),
    );
    assert!(level.take_sound_events().next().is_none());

    level.call_action(
        revenant,
        ActionFunction::SkelFist,
        Some(player_at(30., 0.)),
    );
    let punch = level.take_sound_events().next().unwrap();
    assert_eq!(punch.effect, SoundEffect::Monster("DSSKEPCH"));
    assert_eq!(punch.origin, SoundOrigin::Actor(revenant));
}

#[test]
fn tracer_launch_uses_its_doom_missile_sight_sound() {
    let (mut level, _) = fired_tracer();
    let launch = level.take_sound_events().next().unwrap();
    assert_eq!(launch.effect, SoundEffect::Monster("DSSKEATK"));
}

#[test]
fn a_revenant_fires_a_tracer_from_16_units_higher_one_move_ahead() {
    let (level, tracer) = fired_tracer();
    let tracer = level.actor(tracer).unwrap();
    // Half a move on spawning and one more: 15 units out. It starts 48
    // units up, less half its 0.4 unit drop per tic.
    assert!((tracer.position().x - 15.).abs() < 1e-9);
    assert!((tracer.feet_z() - 47.8).abs() < 1e-9);
    assert_eq!(tracer.target(), Some(ActorTarget::Player));
}

#[test]
fn tracers_turn_and_climb_toward_their_target_every_fourth_tic() {
    let (mut level, tracer) = fired_tracer();
    let player = Some(player_at(0., 400.));
    let momentum = |level: &RuntimeLevel| level.actor(tracer).unwrap().momentum;
    level.level_tics = 1;
    level.tracer(tracer, player);
    assert_eq!(momentum(&level)[1], 0.);
    assert!(count(&level, ActorClass::BulletPuff).is_empty());

    level.level_tics = 4;
    level.tracer(tracer, player);
    let [dx, dy, dz] = momentum(&level);
    assert!((dy.atan2(dx).to_degrees() - 16.875).abs() < 1e-9);
    // Its target is lower than it aims, but it falls faster than needed.
    assert!((dz - (-0.4 + 0.125)).abs() < 1e-9);
    assert_eq!(count(&level, ActorClass::BulletPuff).len(), 1);
    assert_eq!(count(&level, ActorClass::RevenantTracerSmoke).len(), 1);
}

#[test]
fn a_tracer_homes_in_on_a_player_who_sidesteps() {
    let (mut level, _) = fired_tracer();
    let revenant = count(&level, ActorClass::Revenant).pop().unwrap();
    level.remove_actor(revenant);
    let player = Some(player_at(300., 150.));
    let mut hits = Vec::new();
    for _ in 0..100 {
        level.step_actors(player);
        hits.extend(level.take_player_damage());
    }
    let &[hit] = hits.as_slice() else { panic!("{hits:?}") };
    assert!((10..=80).contains(&hit) && hit % 10 == 0);
}
