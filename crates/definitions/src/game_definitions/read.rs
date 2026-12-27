//! Reads the tables in `data/`, whose comments describe their columns.
//!
//! The files are part of the program, so the tests check that every row
//! reads; a row that does not is left out.

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::Error;

use super::{
    FirstStates, GameDefinitions, SpriteId, State, StateId, WeaponFirstStates,
};
use crate::LumpName;
use crate::actors::{ActionFunction, ActorClass};

pub(super) const STATES: &str = include_str!("../../data/states.txt");
pub(super) const SPRITES: &str = include_str!("../../data/sprites.txt");
pub(super) const THINGS: &str = include_str!("../../data/things.txt");
pub(super) const WEAPONS: &str = include_str!("../../data/weapons.txt");

pub(super) fn builtin() -> GameDefinitions {
    let sprites: Vec<_> = rows(SPRITES).filter_map(sprite).collect();
    GameDefinitions {
        states: rows(STATES).filter_map(|row| state(row, &sprites)).collect(),
        actors: actors(),
        weapons: rows(WEAPONS).filter_map(weapon).collect(),
        sprites,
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

fn state(row: &str, sprites: &[LumpName]) -> Option<State> {
    let mut columns = row.split_whitespace().skip(2);
    let name = columns.next()?;
    let sprite = sprites.iter().position(|it| it.as_str() == name)?;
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
    })
}

fn state_id(number: &str) -> Option<StateId> {
    number.parse().ok().map(StateId)
}

fn weapon(row: &str) -> Option<WeaponFirstStates> {
    let mut states = row.split_whitespace().skip(4).map(state_id);
    Some(WeaponFirstStates {
        select: states.next()??,
        deselect: states.next()??,
        ready: states.next()??,
        fire: states.next()??,
        flash: states.next()??,
    })
}

/// The first states of every class, in the order of [`ActorClass`].
fn actors() -> Vec<FirstStates> {
    let mut actors = Vec::new();
    // The boss brain's explosion is no thing of its own: the original spawns
    // a rocket and puts it in this state.
    let spawn = StateId::BRAIN_EXPLODE;
    let explosion = FirstStates { spawn, ..FirstStates::default() };
    set(&mut actors, ActorClass::BrainExplosion, explosion);
    let mut class = None;
    let mut first = FirstStates::default();
    for row in rows(THINGS) {
        if let Some(heading) = row.strip_prefix("thing ") {
            if let Some(class) = class {
                set(&mut actors, class, first);
            }
            class = heading.split_whitespace().nth(2).and_then(actor_class);
            first = FirstStates::default();
        } else {
            read_first_states(&mut first, row);
        }
    }
    if let Some(class) = class {
        set(&mut actors, class, first);
    }
    actors
}

fn set(actors: &mut Vec<FirstStates>, class: ActorClass, first: FirstStates) {
    let index = class as usize;
    if index >= actors.len() {
        actors.resize(index + 1, FirstStates::default());
    }
    if let Some(slot) = actors.get_mut(index) {
        *slot = first;
    }
}

/// The class of this name; `None` for a decoration or an item without one.
pub(super) fn actor_class(name: &str) -> Option<ActorClass> {
    let name: serde::de::value::StrDeserializer<'_, Error> =
        name.into_deserializer();
    ActorClass::deserialize(name).ok()
}

fn read_first_states(first: &mut FirstStates, row: &str) {
    for (key, value) in
        row.split_whitespace().filter_map(|it| it.split_once('='))
    {
        let state = match key {
            "spawn" => &mut first.spawn,
            "see" => &mut first.see,
            "melee" => &mut first.melee,
            "missile" => &mut first.missile,
            "pain" => &mut first.pain,
            "death" => &mut first.death,
            "xdeath" => &mut first.xdeath,
            "raise" => &mut first.raise,
            _ => continue,
        };
        *state = state_id(value).unwrap_or_default();
    }
}
