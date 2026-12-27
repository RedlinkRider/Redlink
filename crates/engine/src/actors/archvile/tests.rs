use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{
    ActorId, ActorTarget, ActorTracePoint, MapPoint, RuntimeLevel, SightBody,
    SoundOrigin, trace_actors,
};
use redlink_definitions::actors::{ActorClass, StateLabel};

const ARCHVILE: u16 = 64;
const BARON: u16 = 3003;
const ZOMBIEMAN: u16 = 3004;
const CYBERDEMON: u16 = 16;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player() -> SightBody {
    SightBody { position: point(300., 0.), feet_z: 0., height: 56. }
}

/// An open room with an arch-vile at the origin targeting `target`.
fn room(target: ActorTarget) -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let vile = level.add_test_monster(point(0., 0.), ARCHVILE);
    level.actor_mut(vile).unwrap().target = Some(target);
    (level, vile)
}

fn fire(level: &RuntimeLevel) -> ActorId {
    let fires: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::ArchvileFire)
        })
        .map(|actor| actor.id())
        .collect();
    let &[fire] = fires.as_slice() else { panic!("{fires:?}") };
    fire
}

#[test]
fn the_fire_burns_24_units_in_front_of_where_the_player_faces() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.set_player_angle_degrees(90.);
    level.vile_target(vile, Some(player()));
    let fire = level.actor(fire(&level)).unwrap();
    assert!((fire.position().x - 300.).abs() < 1e-9);
    assert!((fire.position().y - 24.).abs() < 1e-9);
    assert_eq!(fire.target(), Some(ActorTarget::Player));
}

#[test]
fn the_attack_hurts_and_launches_the_player_then_the_fire_explodes() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.vile_target(vile, Some(player()));
    level.vile_attack(vile, Some(player()));
    let hits: Vec<_> = level
        .take_player_hits()
        .iter()
        .map(|hit| (hit.damage, hit.rise))
        .collect();
    // The fire explodes 24 units before the player, 8 from its edge.
    assert_eq!(hits, [(20, Some(10.)), (62, None)]);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert!(sounds.iter().any(|sound| {
        sound.effect == redlink_definitions::SoundEffect::Explosion
            && sound.position == Some(point(0., 0.))
    }));
}

#[test]
fn vile_start_and_fire_actions_emit_their_positional_sounds() {
    use redlink_definitions::actors::ActionFunction;
    let (mut level, vile) = room(ActorTarget::Player);
    let position = level.actor(vile).unwrap().position();
    level.call_action(vile, ActionFunction::VileStart, None);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    assert_eq!(
        sounds[0].effect,
        redlink_definitions::SoundEffect::Monster("DSVILATK")
    );
    assert_eq!(sounds[0].position, Some(position));

    level.vile_target(vile, Some(player()));
    let fire = fire(&level);
    for (action, lump) in [
        (ActionFunction::StartFire, "DSFLAMST"),
        (ActionFunction::FireCrackle, "DSFLAME"),
    ] {
        level.call_action(fire, action, Some(player()));
        let sounds: Vec<_> = level.take_sound_events().collect();
        assert_eq!(sounds.len(), 1);
        assert_eq!(
            sounds[0].effect,
            redlink_definitions::SoundEffect::Monster(lump)
        );
        assert_eq!(
            sounds[0].position,
            level.actor(fire).map(|actor| actor.position())
        );
    }
}

#[test]
fn the_attack_launches_monsters_by_their_mass() {
    let (mut level, _) = room(ActorTarget::Player);
    let baron = level.add_test_monster(point(300., 0.), BARON);
    let vile = level.add_test_monster(point(0., 100.), ARCHVILE);
    level.actor_mut(vile).unwrap().target = Some(ActorTarget::Actor(baron));
    level.vile_target(vile, None);
    level.vile_attack(vile, None);
    let baron = level.actor(baron).unwrap();
    assert!((baron.momentum[2] - 1.).abs() < 1e-9);
    assert!(baron.health() < 1000);
}

#[test]
fn an_archvile_wakes_and_burns_the_player_in_sight() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let mut hits = Vec::new();
    for _ in 0..1050 {
        level.step_actors(Some(player()));
        hits.extend(level.take_player_hits());
    }
    assert!(hits.iter().any(|hit| hit.damage == 20 && hit.rise == Some(10.)));
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label().unwrap()
}

/// Kills a monster of `type_id` at `at` and lets its death play out.
fn corpse(
    level: &mut RuntimeLevel,
    type_id: u16,
    at: MapPoint,
    health: u16,
) -> ActorId {
    let id = level.add_test_monster(at, type_id);
    level.damage_actor(id, health, None);
    for _ in 0..100 {
        level.step_actors(None);
    }
    id
}

#[test]
fn a_moving_archvile_raises_a_corpse_in_its_stride_and_heals() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    assert_eq!(label(&level, dead), StateLabel::Death);
    level.vile_chase(vile, None);
    assert_eq!(label(&level, dead), StateLabel::Raise);
    assert_eq!(level.actor(dead).unwrap().health(), 20);
    assert_eq!(label(&level, vile), StateLabel::Heal);
}

#[test]
fn every_monster_the_original_raises_stands_up_and_chases() {
    for (type_id, health, radius) in [
        (ZOMBIEMAN, 20, 20.),
        (9, 30, 20.),
        (3001, 60, 20.),
        (3002, 150, 30.),
        (58, 150, 30.),
        (3005, 400, 31.),
        (BARON, 1000, 24.),
        (65, 70, 20.),
        (69, 500, 24.),
        (84, 50, 20.),
        (68, 500, 64.),
        (67, 600, 48.),
        (66, 300, 20.),
    ] {
        let (mut level, vile) = room(ActorTarget::Player);
        level.actor_mut(vile).unwrap().target = None;
        // Within reach of the stride but clear of the arch-vile itself.
        let at = point(radius + 25., 0.);
        let dead = corpse(&mut level, type_id, at, health);
        level.vile_chase(vile, None);
        assert_eq!(label(&level, dead), StateLabel::Raise, "{type_id}");
        level.remove_actor(vile);
        for _ in 0..60 {
            level.step_actors(None);
        }
        assert!(level.actor(dead).unwrap().is_alive(), "{type_id}");
        assert!(
            matches!(label(&level, dead), StateLabel::See | StateLabel::Spawn),
            "{type_id}"
        );
    }
}

#[test]
fn only_corpses_of_classes_that_rise_and_lie_in_reach_are_raised() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let cyberdemon = corpse(&mut level, CYBERDEMON, point(50., 0.), 4000);
    let far = corpse(&mut level, ZOMBIEMAN, point(200., 0.), 20);
    level.vile_chase(vile, None);
    assert_eq!(label(&level, cyberdemon), StateLabel::Death);
    assert_eq!(label(&level, far), StateLabel::Death);
    assert_ne!(label(&level, vile), StateLabel::Heal);
}

/// A zombieman corpse crushed into gibs, then raised by the arch-vile.
fn raised_gibs(ghost_monsters: bool) -> (RuntimeLevel, ActorId) {
    raised_gibs_under(CompatLevel::Doom19, ghost_monsters)
}

fn raised_gibs_under(
    compat: CompatLevel,
    ghost_monsters: bool,
) -> (RuntimeLevel, ActorId) {
    let (mut level, vile) = room(ActorTarget::Player);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    level.set_ghost_monsters(ghost_monsters);
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    let sector = level.sector_id(0).unwrap();
    level.sector_mut(sector).unwrap().ceiling_height = 10.;
    level.crush_corpses(sector);
    level.sector_mut(sector).unwrap().ceiling_height = 128.;
    level.vile_chase(vile, None);
    assert_eq!(label(&level, vile), StateLabel::Heal);
    for _ in 0..40 {
        level.step_actors(None);
    }
    (level, dead)
}

#[test]
fn crushed_corpses_rise_as_ghost_monsters_that_hitscans_miss() {
    let (level, ghost) = raised_gibs(true);
    let actor = level.actor(ghost).unwrap();
    assert!(actor.is_alive() && actor.is_shootable() && actor.is_solid());
    assert_eq!((actor.radius(), actor.height()), (0., 0.));
    let shot = |y| ActorTracePoint { position: point(50., y), z: 28. };
    assert!(trace_actors(&level, shot(-100.), shot(100.), None).is_empty());
}

#[test]
fn ghost_monsters_still_walk() {
    let (mut level, ghost) = raised_gibs(true);
    let before = level.actor(ghost).unwrap().position();
    for _ in 0..200 {
        level.step_actors(Some(player()));
    }
    assert_ne!(level.actor(ghost).unwrap().position(), before);
}

#[test]
fn crushed_corpses_rise_whole_without_ghost_monsters_or_in_boom() {
    for (level, raised) in
        [raised_gibs(false), raised_gibs_under(CompatLevel::Boom, true)]
    {
        let actor = level.actor(raised).unwrap();
        assert!(actor.is_alive());
        assert_eq!((actor.radius(), actor.height()), (20., 56.));
    }
}

#[test]
fn a_raised_zombieman_stands_up_and_is_alive_again() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    level.vile_chase(vile, None);
    for _ in 0..40 {
        level.step_actors(None);
    }
    assert!(level.actor(dead).unwrap().is_alive());
    assert!(!matches!(
        label(&level, dead),
        StateLabel::Raise | StateLabel::Death
    ));
}

#[test]
fn a_corpse_raised_whole_is_found_in_every_block_its_box_reaches() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.set_ghost_monsters(false);
    // A block edge at x = 60, inside the risen zombieman's box.
    level.set_test_blockmap_origin(point(-68., 0.));
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    let sector = level.sector_id(0).unwrap();
    level.sector_mut(sector).unwrap().ceiling_height = 10.;
    level.crush_corpses(sector);
    level.sector_mut(sector).unwrap().ceiling_height = 128.;
    // Moving the gibs links them to their center's block alone.
    assert!(level.set_actor_pose(dead, point(50., 0.), 0.));
    level.vile_chase(vile, None);
    let beyond_edge =
        level.actors_near(point(75., 0.), 8.).any(|actor| actor.id() == dead);
    assert!(beyond_edge);
}

#[test]
fn a_raised_corpse_plays_the_resurrection_sound_at_its_position() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    let _ = level.take_sound_events().count();
    level.vile_chase(vile, None);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    assert_eq!(
        sounds[0].effect,
        redlink_definitions::SoundEffect::Monster("DSSLOP")
    );
    assert_eq!(sounds[0].origin, SoundOrigin::Actor(dead));
    assert_eq!(sounds[0].position, level.actor(dead).map(|a| a.position()));
}

#[test]
fn a_flag_changes_one_actor_until_it_is_raised() {
    let (mut level, vile) = room(ActorTarget::Player);
    level.actor_mut(vile).unwrap().target = None;
    let dead = corpse(&mut level, ZOMBIEMAN, point(50., 0.), 20);
    let other = corpse(&mut level, ZOMBIEMAN, point(200., 0.), 20);
    level.actor_mut(dead).unwrap().flags.shadow = true;
    assert!(!level.actor(other).unwrap().flags().shadow);
    level.vile_chase(vile, None);
    let raised = level.actor(dead).unwrap();
    assert!(raised.is_alive() && raised.is_solid());
    assert!(!raised.flags().shadow);
}
