use super::super::super::{MapPoint, RuntimeLevel, SightBody};
use super::super::ActorId;
use redlink_definitions::actors::{ActorClass, BossDeathEffect, StateLabel};

const BOSS_BRAIN: u16 = 88;
/// Long enough for the brain's death states to finish, which take 120 tics.
const DEATH_TICS: u32 = 130;
/// The explosions a single scream starts across the room.
const SCREAM_EXPLOSIONS: usize = 65;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a boss brain at the origin.
fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    let brain = level.add_test_monster(point(0., 0.), BOSS_BRAIN);
    (level, brain)
}

fn player() -> Option<SightBody> {
    Some(SightBody { position: point(-300., 0.), feet_z: 0., height: 56. })
}

fn explosions(level: &RuntimeLevel) -> usize {
    level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                state.definition().class == ActorClass::BrainExplosion
            })
        })
        .count()
}

#[test]
fn a_hurt_brain_flinches_and_returns_to_its_idle_frame() {
    let (mut level, brain) = room();
    level.damage_actor(brain, 10, player());
    let label = |level: &RuntimeLevel| {
        level.actor(brain).and_then(|actor| actor.state()).map(|s| s.label())
    };
    assert_eq!(label(&level), Some(StateLabel::Pain));
    for _ in 0..40 {
        level.step_actors(player());
    }
    assert_eq!(label(&level), Some(StateLabel::Spawn));
}

#[test]
fn a_dying_brain_fills_its_room_with_explosions() {
    let (mut level, brain) = room();
    level.damage_actor(brain, 1000, player());
    assert_eq!(explosions(&level), SCREAM_EXPLOSIONS);
}

#[test]
fn the_level_exits_once_the_brain_has_finished_dying() {
    let (mut level, brain) = room();
    level.damage_actor(brain, 1000, player());
    let mut effects = Vec::new();
    for _ in 0..DEATH_TICS {
        level.step_actors(player());
        effects.extend(level.take_boss_death_effects());
    }
    assert_eq!(effects, [BossDeathEffect::ExitLevel]);
}

#[test]
fn an_explosion_starts_the_next_one_beside_it() {
    let (mut level, brain) = room();
    level.brain_explode(brain);
    let spawned: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                state.definition().class == ActorClass::BrainExplosion
            })
        })
        .map(|actor| actor.position)
        .collect();
    let &[position] = spawned.as_slice() else { panic!() };
    assert!((position.x).abs() < 8.0 && position.y.abs() < 1e-9);
}
