use super::*;
use crate::level::MapPoint;
use redlink_definitions::actors::{ActorClass, Mbf21Flag, Mbf21Flags};
use redlink_definitions::{ActorDefinition, GameDefinitions, ThingGroups};

const IMP: u16 = 3001;
const DEMON: u16 = 3002;
const BARREL: u16 = 2035;
/// Of an imp's fireball.
const BALL: u16 = 32;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player_at(x: f64) -> Option<SightBody> {
    Some(SightBody { position: point(x, 0.), feet_z: 0., height: 56. })
}

/// Changes the thing numbered `number` as a patch would.
fn patch(
    level: &mut RuntimeLevel,
    number: u16,
    change: impl FnOnce(&mut ActorDefinition),
) {
    level.patch_test_definitions(|game: &mut GameDefinitions| {
        let mut thing = *game.thing(number).unwrap();
        change(&mut thing);
        game.replace_thing(number, thing);
    });
}

/// An open room whose imps throw fireballs with `flags`.
fn room(flags: u32) -> RuntimeLevel {
    let corners = [(-512., -512.), (512., -512.), (512., 512.), (-512., 512.)]
        .map(|(x, y)| point(x, y));
    let lines: Vec<_> = (0..4)
        .map(|side| (corners[side], corners[(side + 1) % 4], Some(0), None, 0))
        .collect();
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-400., 0.));
    patch(&mut level, BALL, |ball| {
        ball.flags.mbf21 = Mbf21Flags::from_bits(flags);
    });
    level
}

/// Throws a fireball from an imp at -200 to the right and lets it fly.
fn throw(level: &mut RuntimeLevel, player: Option<SightBody>) {
    let imp = level.add_test_monster(point(-200., 0.), IMP);
    let target = player_at(400.).unwrap();
    level.spawn_missile(imp, ActorClass::DoomImpBall, target, player);
    for _ in 0..70 {
        let balls: Vec<_> = level
            .actors()
            .filter(|actor| actor.flags().missile)
            .map(RuntimeActor::id)
            .collect();
        for ball in balls {
            level.fly_missile(ball, player);
        }
    }
}

#[test]
fn a_ripping_missile_hurts_all_in_its_way_again_and_again() {
    for (flags, hurts_second) in [(0, false), (Mbf21Flag::Rip.bit(), true)] {
        let mut level = room(flags);
        let first = level.add_test_monster(point(-60., 0.), DEMON);
        let second = level.add_test_monster(point(60., 0.), DEMON);
        for id in [first, second] {
            level.actor_mut(id).unwrap().health = 10_000;
        }
        throw(&mut level, None);
        let lost = |id| 10_000 - level.actor(id).unwrap().health;
        assert!(lost(first) >= 3);
        assert_eq!(lost(first) > 24, hurts_second);
        assert_eq!(lost(second) > 0, hurts_second);
        let still = level.actor(first).unwrap().momentum;
        assert_eq!(still == [0.; 3], hurts_second, "rips do not push");
    }
}

#[test]
fn a_ripping_missile_hurts_the_player_on_its_way() {
    let mut level = room(Mbf21Flag::Rip.bit());
    let demon = level.add_test_monster(point(100., 0.), DEMON);
    throw(&mut level, player_at(0.));
    let hits = level.take_player_hits();
    assert!(hits.len() > 1 && hits.iter().all(|hit| !hit.thrusts));
    assert!(level.actor(demon).unwrap().health < 150);
}

#[test]
fn a_ripping_missile_still_ends_at_its_shooters_kind() {
    let mut level = room(Mbf21Flag::Rip.bit());
    let imp = level.add_test_monster(point(0., 0.), IMP);
    let demon = level.add_test_monster(point(100., 0.), DEMON);
    throw(&mut level, None);
    assert_eq!(level.actor(imp).unwrap().health, 60);
    assert_eq!(level.actor(demon).unwrap().health, 150);
}

#[test]
fn projectile_groups_replace_species() {
    for (imps, demons, imp_hurt, demon_hurt) in [
        (None, None, false, true),
        (Some(-1), None, true, true),
        (Some(4), Some(4), false, false),
        (Some(4), Some(5), false, true),
    ] {
        let group =
            |projectile| ThingGroups { projectile, ..ThingGroups::default() };
        for (number, hurt) in [(IMP, imp_hurt), (DEMON, demon_hurt)] {
            let mut level = room(Mbf21Flag::Rip.bit());
            patch(&mut level, 12, |imp| imp.groups = group(imps));
            patch(&mut level, 13, |demon| demon.groups = group(demons));
            let id = level.add_test_monster(point(0., 0.), number);
            level.actor_mut(id).unwrap().health = 10_000;
            throw(&mut level, None);
            let lost = level.remove_actor(id).unwrap().health < 10_000;
            assert_eq!(lost, hurt, "{imps:?} {demons:?} {number}");
        }
    }
}

#[test]
fn an_infighting_group_does_not_turn_on_its_own() {
    for (group, turns) in [(None, true), (Some(1), false)] {
        let mut level = room(0);
        let groups =
            ThingGroups { infighting: group, ..ThingGroups::default() };
        patch(&mut level, 12, |imp| imp.groups = groups);
        patch(&mut level, 13, |demon| demon.groups = groups);
        let demon = level.add_test_monster(point(0., 0.), DEMON);
        level.actor_mut(demon).unwrap().health = 10_000;
        throw(&mut level, None);
        let demon = level.actor(demon).unwrap();
        assert!(demon.health < 10_000);
        assert_eq!(demon.target.is_some(), turns);
    }
}

#[test]
fn splash_damage_follows_groups_and_flags() {
    let boss = Mbf21Flag::Boss.bit();
    let forced = Mbf21Flag::ForceRadiusDamage.bit();
    for (group, demon_flags, barrel_flags, hurt) in [
        (None, 0, 0, true),
        (Some(0), 0, 0, false),
        (None, boss, 0, false),
        (None, boss, forced, true),
    ] {
        let mut level = room(0);
        let groups = ThingGroups { splash: group, ..ThingGroups::default() };
        patch(&mut level, 13, |demon| {
            demon.groups = groups;
            demon.flags.mbf21 = Mbf21Flags::from_bits(demon_flags);
        });
        patch(&mut level, 31, |barrel| {
            barrel.groups = groups;
            barrel.flags.mbf21 = Mbf21Flags::from_bits(barrel_flags);
        });
        let demon = level.add_test_monster(point(0., 0.), DEMON);
        let barrel = level.add_test_monster(point(60., 0.), BARREL);
        level.radius_attack(barrel, 100, None);
        assert_eq!(level.actor(demon).unwrap().health < 150, hurt);
    }
}

#[test]
fn a_things_own_melee_range_and_fast_speed_count() {
    let mut level = room(0);
    let demon = level.add_test_monster(point(0., 0.), DEMON);
    let near = |level: &RuntimeLevel| {
        let demon = level.actor(demon).unwrap();
        level.in_melee_range(demon, player_at(100.).unwrap())
    };
    level.actor_mut(demon).unwrap().target = Some(ActorTarget::Player);
    assert!(!near(&level));
    patch(&mut level, 13, |demon| {
        demon.melee_range = 128.;
        demon.fast_speed = Some(18);
    });
    let game = level.definitions();
    assert_eq!(game.thing(13).unwrap().walking_speed(true), 18);
    assert_eq!(game.thing(13).unwrap().walking_speed(false), 10);
    let demon = level.add_test_monster(point(0., 0.), DEMON);
    level.actor_mut(demon).unwrap().target = Some(ActorTarget::Player);
    let demon = level.actor(demon).unwrap();
    assert!(level.in_melee_range(demon, player_at(100.).unwrap()));
}

#[test]
fn low_gravity_pulls_an_eighth_as_hard() {
    let mut level = room(0);
    let id = level.add_test_monster(point(0., 0.), DEMON);
    let demon = level.actor_mut(id).unwrap();
    demon.feet_z = 60.;
    demon.grounded = false;
    demon.flags.mbf21 = Mbf21Flags::from_bits(Mbf21Flag::LowGravity.bit());
    level.move_vertically(id, None);
    level.move_vertically(id, None);
    assert_eq!(level.actor(id).unwrap().momentum[2], -0.375);
}
