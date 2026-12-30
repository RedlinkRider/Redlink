use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody, SkillLevel};
use redlink_definitions::actors::{ActorClass, Id24Flag, Id24Flags};
use redlink_definitions::{ActorDefinition, GameDefinitions, Respawning};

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
    level.set_test_skill(skill);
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
        level.actors().any(|actor| actor.is_alive() && actor.is_shootable())
    })
}

fn teleport_fogs(level: &RuntimeLevel) -> Vec<(MapPoint, f64)> {
    level
        .actors()
        .filter(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::TeleportFog)
        })
        .map(|fog| (fog.position(), fog.feet_z()))
        .collect()
}

#[test]
fn nightmare_corpses_rise_at_their_map_spot_after_12_seconds() {
    let (mut level, corpse) = corpse_room(SkillLevel::Nightmare);
    let tics = wait_for_rise(&mut level, None).unwrap();
    assert!(tics > 12 * 35);
    assert!(level.actor(corpse).is_none());
    let monster = level
        .actors()
        .find(|actor| actor.is_alive() && actor.is_shootable())
        .unwrap();
    assert_eq!(monster.position(), point(0., 0.));
    assert_eq!(monster.health(), 20);
    assert_eq!(monster.reaction_time, 18);
    assert_eq!(level.kill_totals(), (1, 1));
}

#[test]
fn a_rising_corpse_leaves_teleport_fog_where_it_lay_and_where_it_rises() {
    let (mut level, corpse) = corpse_room(SkillLevel::Nightmare);
    // Pushed off its spot, the corpse lies apart from where it rises.
    assert!(level.set_actor_pose(corpse, point(100., 0.), 0.));
    wait_for_rise(&mut level, None).unwrap();
    assert_eq!(
        teleport_fogs(&level),
        [(point(100., 0.), 0.), (point(0., 0.), 0.)]
    );
    let sounds: Vec<_> = level
        .take_sound_events()
        .filter(|event| {
            event.effect == redlink_definitions::SoundEffect::Teleport
        })
        .map(|event| event.position)
        .collect();
    assert_eq!(sounds, [Some(point(100., 0.)), Some(point(0., 0.))]);
}

#[test]
fn fast_monsters_stay_dead_below_nightmare_without_respawn() {
    let (mut level, corpse) = corpse_room(SkillLevel::Hard);
    level.set_test_monster_options(true, false);
    assert_eq!(wait_for_rise(&mut level, None), None);
    assert!(level.actor(corpse).is_some());
}

#[test]
fn respawn_brings_corpses_back_below_nightmare() {
    let (mut level, corpse) = corpse_room(SkillLevel::Easy);
    level.set_test_monster_options(false, true);
    assert!(wait_for_rise(&mut level, None).unwrap() > 12 * 35);
    assert!(level.actor(corpse).is_none());
}

#[test]
fn a_corpse_does_not_rise_under_the_player() {
    let (mut level, _) = corpse_room(SkillLevel::Nightmare);
    let player =
        SightBody { position: point(10., 0.), feet_z: 0., height: 56. };
    assert_eq!(wait_for_rise(&mut level, Some(player)), None);
}

#[test]
fn a_monster_the_map_did_not_hold_rises_where_it_died_in_mbf21() {
    for (rules, rises) in
        [(CompatLevel::Mbf, false), (CompatLevel::Mbf21, true)]
    {
        let (mut level, corpse) = corpse_room(SkillLevel::Nightmare);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.actor_mut(corpse).unwrap().map_thing = None;
        level.set_actor_pose(corpse, point(100., 50.), 0.);
        assert_eq!(wait_for_rise(&mut level, None).is_some(), rises);
        if rises {
            let monster = level.actors().find(|it| it.is_alive()).unwrap();
            assert_eq!(monster.position(), point(100., 50.));
        }
    }
}

/// As [`corpse_room`] on Nightmare, for zombiemen that rise as `change` says.
fn changed_corpse_room(
    change: impl FnOnce(&mut ActorDefinition),
) -> (RuntimeLevel, ActorId) {
    let mut game = GameDefinitions::builtin().clone();
    let mut thing = *game.actor(ActorClass::ZombieMan);
    change(&mut thing);
    game.replace_thing(2, thing);
    let (mut level, corpse) = corpse_room(SkillLevel::Nightmare);
    level.remove_actor(corpse);
    level.set_test_definitions(Box::leak(Box::new(game)));
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    level.damage_actor(id, 20, None);
    (level, id)
}

#[test]
fn the_class_says_when_it_rises_and_whether() {
    let (mut level, _) = changed_corpse_room(|zombie| {
        zombie.respawning = Respawning { min_tics: 70, dice: 255 };
    });
    // The first try after two seconds wins.
    assert!((70..70 + 64).contains(&wait_for_rise(&mut level, None).unwrap()));
    let (mut level, _) = changed_corpse_room(|zombie| {
        zombie.respawning = Respawning { min_tics: 2_100, dice: 255 };
    });
    assert!(wait_for_rise(&mut level, None).unwrap() >= 2_100);
    let (mut level, _) = changed_corpse_room(|zombie| {
        zombie.respawning.dice = -1;
    });
    assert_eq!(wait_for_rise(&mut level, None), None);
    let (mut level, _) = changed_corpse_room(|zombie| {
        zombie.flags.id24 = Id24Flags::from_bits(Id24Flag::NoRespawn.bit());
    });
    assert_eq!(wait_for_rise(&mut level, None), None);
}
