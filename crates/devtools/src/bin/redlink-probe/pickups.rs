//! Pickups: the player steps onto items of each kind in five states, from
//! fresh to armed, hurt and powered up.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use redlink_engine::{
    BeholdPower, LevelOptions, PlayerBody, PlayerCommand, RuntimeThing,
    SimulationRate, SkillLevel, World, doom_pickup_kind,
};

use super::digest::Digest;
use super::{Game, Probe};

/// Maps of each WAD the pickups cover.
const MAPS: usize = 4;

/// How the player is before a pickup: fresh; armed; hurt; armed, hurt and
/// berserk; with the chainsaw, invulnerable and with light amplification.
const STATES: u8 = 5;

pub(super) fn pickups(probe: &Probe, game: &Game) -> String {
    let mut text = String::new();
    let step = SimulationRate::DEFAULT.step_seconds();
    let maps = if probe.quick { 1 } else { MAPS };
    for &map in game.maps.iter().take(maps) {
        let options = LevelOptions {
            skill: SkillLevel::from_number(4),
            ..LevelOptions::default()
        };
        let Ok(loaded) = game.load(map, options) else { continue };
        let Ok(body) = PlayerBody::spawn(&loaded.level) else { continue };
        let base = World::new(loaded.level, body);
        let items: Vec<RuntimeThing> = base
            .level()
            .things()
            .filter(|thing| {
                doom_pickup_kind(base.level().definitions(), thing.type_id)
                    .is_some()
            })
            .cloned()
            .collect();
        let mut kinds = BTreeSet::new();
        for item in items {
            // Every kind once, then a fifth of the rest.
            if !kinds.insert(item.type_id)
                && kinds.len() > 3
                && item.id.index() % 5 != 0
            {
                continue;
            }
            for state in 0..STATES {
                let mut world = base.clone();
                prepare(world.body_mut(), state);
                let arrived = world.teleport_player(item.position, 0);
                let mut digest = Digest::new();
                for _ in 0..3 {
                    let command = PlayerCommand::default();
                    digest.outcome(&world.advance(command, false, step));
                }
                digest.player(world.body());
                let _ = writeln!(
                    text,
                    "{} item {} type {} state {state} tp {arrived} collected {} \
                     {:016x}",
                    map.as_str(),
                    item.id.index(),
                    item.type_id,
                    world.level().thing_collected(item.id),
                    digest.value()
                );
            }
        }
    }
    text
}

fn prepare(body: &mut PlayerBody, state: u8) {
    match state {
        1 => body.give_all_weapons(true),
        2 => {
            body.apply_damage(90);
        }
        3 => {
            body.give_all_weapons(false);
            body.apply_damage(60);
            body.toggle_power(BeholdPower::Strength);
        }
        4 => {
            body.give_choppers();
            body.toggle_power(BeholdPower::Invulnerability);
            body.toggle_power(BeholdPower::LightAmplification);
        }
        _ => {}
    }
}
