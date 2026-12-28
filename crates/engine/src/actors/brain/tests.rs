use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{
    ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody, SkillLevel,
    SoundOrigin,
};
use redlink_definitions::actors::{
    ActionFunction, ActorClass, BossDeathEffect, StateLabel,
};

const BOSS_SPIT: u16 = 89;
const BOSS_TARGET: u16 = 87;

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
                state.class() == ActorClass::BrainExplosion
            })
        })
        .count()
}

#[test]
fn a_hurt_brain_flinches_and_returns_to_its_idle_frame() {
    let (mut level, brain) = room();
    level.damage_actor(brain, 10, player());
    assert!(
        level
            .take_sound_events()
            .any(|event| { event.effect.digital_lump() == "DSBOSPN" })
    );
    let label = |level: &RuntimeLevel| {
        level
            .actor(brain)
            .and_then(|actor| actor.state())
            .map(|s| s.label().unwrap())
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
    assert!(
        level
            .take_sound_events()
            .any(|event| { event.effect.digital_lump() == "DSBOSDTH" })
    );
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
                state.class() == ActorClass::BrainExplosion
            })
        })
        .map(|actor| actor.position())
        .collect();
    let &[position] = spawned.as_slice() else { panic!() };
    assert!((position.x).abs() < 8.0 && position.y.abs() < 1e-9);
}

fn spit_room() -> (RuntimeLevel, ActorId, [ActorId; 2]) {
    spit_room_under(128.)
}

/// A large room with a boss spitter, two boss targets and its ceiling at
/// `ceiling`.
fn spit_room_under(ceiling: f64) -> (RuntimeLevel, ActorId, [ActorId; 2]) {
    let lines = [
        (point(-1024., -1024.), point(1024., -1024.), Some(0), None, 0),
        (point(1024., -1024.), point(1024., 1024.), Some(0), None, 0),
        (point(1024., 1024.), point(-1024., 1024.), Some(0), None, 0),
        (point(-1024., 1024.), point(-1024., -1024.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., ceiling)], &lines, point(-900., 0.));
    let eye = level.add_test_monster(point(0., 0.), BOSS_SPIT);
    let first = level.add_test_monster(point(300., 100.), BOSS_TARGET);
    let second = level.add_test_monster(point(-300., 100.), BOSS_TARGET);
    (level, eye, [first, second])
}

fn shots(level: &RuntimeLevel) -> Vec<ActorId> {
    level
        .actors()
        .filter(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::SpawnShot)
        })
        .map(|actor| actor.id())
        .collect()
}

#[test]
fn each_spit_aims_a_spawn_shot_at_the_next_boss_target() {
    let (mut level, eye, [first, second]) = spit_room();
    level.brain_awake();
    assert!(
        level
            .take_sound_events()
            .any(|event| { event.effect.digital_lump() == "DSBOSSIT" })
    );
    level.brain_spit(eye, None);
    assert!(
        level
            .take_sound_events()
            .any(|event| { event.effect.digital_lump() == "DSBOSPIT" })
    );
    level.brain_spit(eye, None);
    let aims: Vec<_> = shots(&level)
        .into_iter()
        .filter_map(|shot| level.actor(shot)?.target)
        .collect();
    assert_eq!(aims, [ActorTarget::Actor(first), ActorTarget::Actor(second)]);
}

#[test]
fn easy_skill_fires_every_other_spit() {
    let (mut level, eye, _) = spit_room();
    level.set_test_skill(SkillLevel::Easy);
    level.brain_awake();
    level.brain_spit(eye, None);
    level.brain_spit(eye, None);
    assert_eq!(shots(&level).len(), 1);
}

#[test]
fn spawn_fly_invalidates_the_shot_before_its_slot_is_reused() {
    let (mut level, eye, _) = spit_room();
    level.brain_awake();
    level.brain_spit(eye, None);
    let shot = shots(&level)[0];
    level.actor_mut(shot).unwrap().reaction_time = 1;
    level.call_action(shot, ActionFunction::SpawnFly, None);

    assert!(level.actor(shot).is_none());
    let fog = level
        .actors()
        .find(|actor| actor.id().index() == shot.index())
        .unwrap();
    assert_eq!(fog.state().unwrap().class(), ActorClass::SpawnFire);
    let fog_id = fog.id();
    assert_ne!(fog_id, shot);

    // A second call would decrement the fog's countdown if lookup used only the slot.
    level.actor_mut(fog_id).unwrap().reaction_time = 2;
    level.call_action(shot, ActionFunction::SpawnFly, None);
    assert_eq!(level.actor(fog_id).unwrap().reaction_time, 2);
}

#[test]
fn a_spawn_shot_brings_one_monster_to_its_target() {
    // Under a low ceiling the shot is held at it instead of exploding.
    for ceiling in [128., 48.] {
        a_spawn_shot_brings_one_monster_under(ceiling);
    }
}

fn a_spawn_shot_brings_one_monster_under(ceiling: f64) {
    let (mut level, eye, _) = spit_room_under(ceiling);
    level.brain_awake();
    level.brain_spit(eye, None);
    for _ in 0..200 {
        level.step_actors(None);
    }
    assert!(shots(&level).is_empty());
    let monsters = level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                let class = state.class();
                state.definition().editor_number.is_some()
                    && !matches!(
                        class,
                        ActorClass::BossSpit | ActorClass::BossTarget
                    )
            })
        })
        .count();
    assert_eq!(monsters, 1, "ceiling {ceiling}");
}

#[test]
fn a_spawned_monster_adds_a_kill_beyond_the_map_total() {
    let (mut level, _) = room();
    let at = (point(200., 0.), 0.);
    level.spawn_monster_at(ActorClass::DoomImp, false, at, player());
    let imp = level
        .actors()
        .find(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::DoomImp)
        })
        .map(|actor| actor.id())
        .unwrap();
    assert_eq!(level.kill_totals(), (0, 0));
    level.damage_actor(imp, 60, player());
    assert_eq!(level.kill_totals(), (1, 0));
}

#[test]
fn a_spawned_monster_telefrags_on_map30_or_everywhere_from_mbf_on() {
    const ZOMBIEMAN: u16 = 3004;
    for (rules, map30, telefrags) in [
        (CompatLevel::Boom, false, false),
        (CompatLevel::Boom, true, true),
        (CompatLevel::Mbf, false, true),
        (CompatLevel::Mbf21, false, true),
    ] {
        let (mut level, _) = room();
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        if map30 {
            level.set_test_map30();
        }
        let standing = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
        let player = Some(SightBody {
            position: point(210., 0.),
            feet_z: 0.,
            height: 56.,
        });
        level.spawn_monster_at(
            ActorClass::DoomImp,
            false,
            (point(200., 0.), 0.),
            player,
        );
        let survived =
            level.actor(standing).is_some_and(|actor| actor.is_alive());
        assert_eq!(survived, !telefrags, "{rules:?}");
        assert_eq!(
            level.take_player_damage(),
            if telefrags { vec![10_000] } else { vec![] }
        );
    }
}

#[test]
fn every_monster_a_spawn_shot_brings_is_listed_for_its_pictures() {
    for roll in 0..=u8::MAX {
        let class = super::spawned_monster(roll);
        assert!(
            redlink_definitions::actors::SPAWN_FLY_MONSTERS.contains(&class),
            "{class:?}"
        );
    }
}

#[test]
fn a_spawn_cube_travels_with_its_own_sound_and_its_fog_plays_teleport() {
    let (mut level, eye, [first, _]) = spit_room();
    level.brain_awake();
    level.brain_spit(eye, None);
    let shot = shots(&level)[0];
    let cube = level.actor(shot).unwrap().position();
    let target = level.actor(first).unwrap().position();
    level.actor_mut(shot).unwrap().reaction_time = 2;
    _ = level.take_sound_events().count();

    level.call_action(shot, ActionFunction::SpawnSound, None);
    let travel: Vec<_> = level.take_sound_events().collect();
    assert_eq!(travel.len(), 1);
    assert_eq!(travel[0].effect.digital_lump(), "DSBOSCUB");
    assert_eq!(travel[0].origin, SoundOrigin::Actor(shot));
    assert_eq!(travel[0].position, Some(cube));

    level.actor_mut(shot).unwrap().reaction_time = 1;
    level.call_action(shot, ActionFunction::SpawnFly, None);
    let arrival: Vec<_> = level.take_sound_events().collect();
    assert!(
        arrival.iter().all(|event| event.effect.digital_lump() != "DSBOSCUB")
    );
    assert!(arrival.iter().any(|event| {
        event.effect == redlink_definitions::SoundEffect::Teleport
            && event.position == Some(target)
    }));
}

#[test]
fn a_spawn_shot_launch_plays_its_positional_spit_sound() {
    let (mut level, eye, _) = spit_room();
    level.brain_awake();
    level.brain_spit(eye, None);
    let shot = shots(&level)[0];
    let position = level.actor(shot).unwrap().position();
    let spits: Vec<_> = level
        .take_sound_events()
        .filter(|event| event.effect.digital_lump() == "DSBOSPIT")
        .collect();
    assert!(spits.iter().any(|event| event.position == Some(position)));
    assert!(spits.iter().any(|event| event.position.is_none()));
}
