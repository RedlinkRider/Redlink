//! Reads the tables in `data/`, whose comments describe their columns.
//!
//! The files are part of the program, so the tests check that every row
//! reads; a row that does not is left out.

use std::collections::HashMap;

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::Error;

use super::cheat::codes_and_names;
use super::slots::Slots;
use super::{
    ActorDefinition, ActorSounds, AmmoDefinition, FirstStates, GameDefinitions,
    MiscDefinition, SoundId, SpriteId, State, StateArguments, StateId,
    WeaponDefinition, WeaponFirstStates,
};
use crate::actors::{
    ActionFunction, ActorClass, ActorFlags, AmmoType, Mbf21Flag, Mbf21Flags,
    WeaponFlag, WeaponFlags,
};
use crate::{EpisodeList, LumpName};

pub(super) const STATES: &str = include_str!("../../data/states.txt");
pub(super) const SPRITES: &str = include_str!("../../data/sprites.txt");
pub(super) const SOUNDS: &str = include_str!("../../data/sounds.txt");
pub(super) const MUSIC: &str = include_str!("../../data/music.txt");
pub(super) const CHEATS: &str = include_str!("../../data/cheats.txt");
pub(super) const THINGS: &str = include_str!("../../data/things.txt");
pub(super) const AMMUNITION: &str = include_str!("../../data/ammunition.txt");
pub(super) const WEAPONS: &str = include_str!("../../data/weapons.txt");

pub(super) fn builtin() -> GameDefinitions {
    let mut sprites: Slots<_> = rows(SPRITES).filter_map(sprite).collect();
    let states = rows(STATES).filter_map(|row| state(row, &sprites)).collect();
    let things = things();
    let mut sounds = lumps("DS", SOUNDS);
    extra_names(&mut sprites, &mut sounds);
    GameDefinitions {
        limit: None,
        states,
        sounds,
        music: lumps("D_", MUSIC),
        others: others(&things),
        map_things: map_things(&things),
        things,
        ammunition: rows(AMMUNITION).filter_map(ammunition).collect(),
        weapons: rows(WEAPONS).filter_map(weapon).collect(),
        sprites,
        misc: MiscDefinition::default(),
        strings: HashMap::new(),
        par_seconds: HashMap::new(),
        map_entries: HashMap::new(),
        episodes: EpisodeList::default(),
        cheats: codes_and_names().map(|(code, _)| code.to_owned()).collect(),
    }
}

/// Names the sprites from 145 and the sounds from 500 that patches may use
/// without naming them. Source: DEHEXTRA.
fn extra_names(sprites: &mut Slots<LumpName>, sounds: &mut Slots<LumpName>) {
    for index in 0..100 {
        if let Ok(name) = format!("SP{index:02}").parse() {
            sprites.set(145 + index, name);
        }
    }
    for index in 0..200 {
        if let Ok(name) = format!("DSFRE{index:03}").parse() {
            sounds.set(500 + index, name);
        }
    }
}

/// The lines of a table that are neither blank nor comments.
pub(super) fn rows(table: &str) -> impl Iterator<Item = &str> {
    table
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn sprite(row: &str) -> Option<LumpName> {
    row.split_whitespace().nth(1)?.parse().ok()
}

fn state(row: &str, sprites: &Slots<LumpName>) -> Option<State> {
    let mut columns = row.split_whitespace().skip(2);
    let name = columns.next()?;
    let sprite = sprites.find(|it| it.as_str() == name)?;
    let &[letter] = columns.next()?.as_bytes() else { return None };
    let tics = columns.next()?.parse().ok()?;
    let marks = columns.next()?;
    let has = |mark| marks.split(',').any(|it| it == mark);
    Some(State {
        sprite: SpriteId(u32::try_from(sprite).ok()?),
        frame: letter.checked_sub(b'A')?,
        bright: has("bright"),
        fast: has("fast"),
        tics,
        action: ActionFunction::from_name(columns.next()?),
        next: state_id(columns.next()?)?,
        // The original's are all 0.
        misc: [0; 2],
        arguments: StateArguments::default(),
    })
}

fn state_id(number: &str) -> Option<StateId> {
    number.parse().ok().map(StateId)
}

/// The lumps a table names, from number 1. 0 is none.
fn lumps(prefix: &str, table: &str) -> Slots<LumpName> {
    let lump = |row: &str| {
        let name = row.split_whitespace().nth(1)?;
        format!("{prefix}{name}").parse().ok()
    };
    let named = rows(table).filter_map(lump);
    [LumpName::default()].into_iter().chain(named).collect()
}

fn ammunition(row: &str) -> Option<AmmoDefinition> {
    let mut columns = row.split_whitespace().skip(2);
    Some(AmmoDefinition {
        max: columns.next()?.parse().ok()?,
        per_clip: columns.next()?.parse().ok()?,
    })
}

fn weapon(row: &str) -> Option<WeaponDefinition> {
    let mut columns = row.split_whitespace().skip(2);
    let ammo_type = match columns.next()?.parse::<usize>() {
        Ok(number) => Some(*AmmoType::ALL.get(number)?),
        Err(_) => None,
    };
    let ammo_use = columns.next()?.parse().ok()?;
    let mut state = || columns.next().and_then(state_id);
    let states = WeaponFirstStates {
        select: state()?,
        deselect: state()?,
        ready: state()?,
        fire: state()?,
        flash: state()?,
    };
    let flags = columns.next().unwrap_or_default().split(',');
    let bits = flags
        .filter_map(WeaponFlag::from_name)
        .fold(0, |bits, flag| bits | flag.bit());
    let flags = WeaponFlags::from_bits(bits);
    Some(WeaponDefinition {
        ammo_type,
        ammo_use,
        ammo_per_shot: None,
        flags,
        states,
    })
}

/// The number of the thing whose class has this name, in any case.
pub(crate) fn thing_number_by_name(name: &str) -> Option<u32> {
    rows(THINGS).filter_map(|row| row.strip_prefix("thing ")).find_map(|it| {
        let mut words = it.split_whitespace();
        let number = words.next()?.parse().ok()?;
        words.nth(1)?.eq_ignore_ascii_case(name).then_some(number)
    })
}

/// The things by number.
fn things() -> Slots<ActorDefinition> {
    let mut things: Vec<ActorDefinition> = Vec::new();
    for row in rows(THINGS) {
        if let Some(heading) = row.strip_prefix("thing ") {
            let mut words = heading.split_whitespace();
            let Some(number) = words.next().and_then(|it| it.parse().ok())
            else {
                continue;
            };
            let class = words.nth(1).and_then(actor_class);
            things.push(ActorDefinition::empty(
                class.unwrap_or(ActorClass::Thing(number)),
            ));
        } else if let Some(thing) = things.last_mut() {
            for (key, value) in
                row.split_whitespace().filter_map(|it| it.split_once('='))
            {
                read_property(thing, key, value);
            }
        }
    }
    // Number 0 is no thing.
    let mut slots = Slots::default();
    for (number, thing) in (1..).zip(things) {
        slots.set(number, thing);
    }
    slots
}

/// The classes without a thing number.
pub(super) fn others(things: &Slots<ActorDefinition>) -> Vec<ActorDefinition> {
    let rocket = ActorClass::Rocket.thing_number();
    let rocket =
        rocket.and_then(|number| things.get(usize::try_from(number).ok()?));
    // The first two are only ever held.
    [ActorClass::Fist, ActorClass::Pistol]
        .map(ActorDefinition::empty)
        .into_iter()
        .chain(rocket.copied().map(brain_explosion))
        .collect()
}

/// The thing number of each editor number. The first thing with an editor
/// number has it, as in `P_SpawnMapThing`.
pub(super) fn map_things(things: &Slots<ActorDefinition>) -> HashMap<u16, u32> {
    let mut numbers = HashMap::new();
    for (number, thing) in things.iter() {
        if let Some(editor_number) = thing.editor_number
            && let Ok(number) = u32::try_from(number)
        {
            numbers.entry(editor_number).or_insert(number);
        }
    }
    numbers
}

/// The boss brain's explosion is no thing of its own: the original spawns a
/// rocket and puts it in the first of these states.
fn brain_explosion(rocket: ActorDefinition) -> ActorDefinition {
    ActorDefinition {
        class: ActorClass::BrainExplosion,
        states: FirstStates {
            spawn: StateId::BRAIN_EXPLODE,
            ..FirstStates::default()
        },
        sounds: ActorSounds::default(),
        flags: ActorFlags { no_blockmap: true, ..ActorFlags::default() },
        ..rocket
    }
}

/// The class of this name; `None` for a decoration or an item without one.
pub(super) fn actor_class(name: &str) -> Option<ActorClass> {
    let name: serde::de::value::StrDeserializer<'_, Error> =
        name.into_deserializer();
    ActorClass::deserialize(name).ok()
}

fn read_property(actor: &mut ActorDefinition, key: &str, value: &str) {
    let number = || value.parse().unwrap_or_default();
    let state = || state_id(value).unwrap_or_default();
    let sound = || SoundId(value.parse().unwrap_or_default());
    match key {
        "editor" => actor.editor_number = value.parse().ok(),
        "drop" => actor.drop_item = value.parse().ok(),
        "health" => actor.health = number(),
        "radius" => actor.radius = value.parse().unwrap_or_default(),
        "height" => actor.height = value.parse().unwrap_or_default(),
        "speed" => actor.speed = speed(value),
        "fast_speed" => actor.fast_speed = Some(speed(value)),
        "mass" => actor.mass = number(),
        "damage" => actor.damage = number(),
        "pain_chance" => actor.pain_chance = number(),
        "reaction" => actor.reaction_time = number(),
        "mbf21" => {
            let flags = value.split(',').filter_map(Mbf21Flag::from_name);
            let bits = flags.fold(0, |bits, flag| bits | flag.bit());
            actor.flags.mbf21 = Mbf21Flags::from_bits(bits);
        }
        "flags" => {
            for flag in value.split(',') {
                read_flag(&mut actor.flags, flag);
            }
        }
        "spawn" => actor.states.spawn = state(),
        "see" => actor.states.see = state(),
        "melee" => actor.states.melee = state(),
        "missile" => actor.states.missile = state(),
        "pain" => actor.states.pain = state(),
        "death" => actor.states.death = state(),
        "xdeath" => actor.states.xdeath = state(),
        "raise" => actor.states.raise = state(),
        "see_sound" => actor.sounds.see = sound(),
        "attack_sound" => actor.sounds.attack = sound(),
        "pain_sound" => actor.sounds.pain = sound(),
        "death_sound" => actor.sounds.death = sound(),
        "active_sound" => actor.sounds.active = sound(),
        _ => {}
    }
}

/// A speed in whole map units, or with a point in 65,536ths of one.
fn speed(value: &str) -> i32 {
    match value.split_once('.') {
        Some((units, _)) => {
            units.parse::<i32>().unwrap_or_default().saturating_mul(65_536)
        }
        None => value.parse().unwrap_or_default(),
    }
}

fn read_flag(flags: &mut ActorFlags, name: &str) {
    let flag = match name {
        "SOLID" => &mut flags.solid,
        "SHOOTABLE" => &mut flags.shootable,
        "COUNTKILL" => &mut flags.count_kill,
        "FLOAT" => &mut flags.float,
        "NOGRAVITY" => &mut flags.no_gravity,
        "SHADOW" => &mut flags.shadow,
        "MISSILE" => &mut flags.missile,
        "NOBLOCKMAP" => &mut flags.no_blockmap,
        "DROPOFF" => &mut flags.dropoff,
        "SPAWNCEILING" => &mut flags.spawn_ceiling,
        "NOSECTOR" => &mut flags.no_sector,
        "NOCLIP" => &mut flags.no_clip,
        "NOBLOOD" => &mut flags.no_blood,
        "SPECIAL" => &mut flags.special,
        "BOUNCES" => &mut flags.bounces,
        "TOUCHY" => &mut flags.touchy,
        "FRIEND" => &mut flags.friend,
        _ => return,
    };
    *flag = true;
}
