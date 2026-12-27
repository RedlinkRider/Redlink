use std::collections::BTreeSet;

use super::read::{self, SPRITES, STATES, THINGS, WEAPONS, rows};
use super::{GameDefinitions, State, StateId};
use crate::actors::{
    ActionFunction, ActorClass, FlowControl, StateLabel, StateSequence, States,
    WeaponType, labeled,
};

fn number(row: &str) -> usize {
    row.split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn every_row_reads_and_is_numbered_in_order() {
    let game = GameDefinitions::builtin();
    for (table, read) in [
        (STATES, game.states.len()),
        (SPRITES, game.sprites.len()),
        (WEAPONS, game.weapons.len()),
    ] {
        let numbers: Vec<_> = rows(table).map(number).collect();
        assert_eq!(numbers, (0..read).collect::<Vec<_>>());
    }
    assert_eq!(game.states.len(), 1_076);
    assert_eq!(game.sprites.len(), 144);
    assert_eq!(game.weapons.len(), WeaponType::ALL.len());
    assert!(game.states.iter().all(|it| game.state(it.next).is_some()));
    for value in rows(THINGS).flat_map(str::split_whitespace) {
        let Some((key, value)) = value.split_once('=') else { continue };
        if matches!(
            key,
            "spawn"
                | "see"
                | "melee"
                | "missile"
                | "pain"
                | "death"
                | "xdeath"
                | "raise"
        ) {
            let state = StateId(value.parse().unwrap());
            assert!(game.state(state).is_some(), "{key}={value}");
        }
    }
}

#[test]
fn the_constants_name_the_states_they_say() {
    let name = |id: StateId| {
        rows(STATES)
            .nth(usize::try_from(id.0).unwrap())
            .and_then(|row| row.split_whitespace().nth(1))
    };
    assert_eq!(name(StateId::NULL), Some("NULL"));
    assert_eq!(name(StateId::LIGHT_DONE), Some("LIGHTDONE"));
    assert_eq!(name(StateId::VILE_HEAL), Some("VILE_HEAL1"));
    assert_eq!(name(StateId::BRAIN_EXPLODE), Some("BRAINEXPLODE1"));
    assert_eq!(name(StateId::GIBS), Some("GIBS"));
}

#[test]
fn only_mbf_s_own_action_functions_are_unknown() {
    let unknown: BTreeSet<_> = rows(STATES)
        .filter_map(|row| row.split_whitespace().nth(6))
        .filter(|&it| it != "-" && ActionFunction::from_name(it).is_none())
        .collect();
    let expected = [
        "BetaSkullAttack",
        "Detonate",
        "Die",
        "FireOldBFG",
        "Mushroom",
        "Stop",
    ];
    assert_eq!(unknown, BTreeSet::from(expected));
}

/// The number of the first state under `label`.
fn first(class: ActorClass, label: StateLabel) -> StateId {
    let game = GameDefinitions::builtin();
    let actor = game.first_states(class);
    let weapon = WeaponType::ALL.into_iter().find(|it| it.class() == class);
    let weapon = weapon.map(|it| game.weapon_states(it)).unwrap_or_default();
    match label {
        StateLabel::Spawn => actor.spawn,
        StateLabel::See => actor.see,
        StateLabel::Melee => actor.melee,
        StateLabel::Missile => actor.missile,
        StateLabel::Pain => actor.pain,
        StateLabel::Death => actor.death,
        StateLabel::XDeath => actor.xdeath,
        StateLabel::Raise => actor.raise,
        StateLabel::Heal => StateId::VILE_HEAL,
        StateLabel::Crush => StateId::GIBS,
        StateLabel::Select => weapon.select,
        StateLabel::Deselect => weapon.deselect,
        StateLabel::Ready => weapon.ready,
        StateLabel::Fire => weapon.fire,
        StateLabel::Flash => weapon.flash,
    }
}

/// The number of the state `flow` leads to.
fn target(
    class: ActorClass,
    label: StateLabel,
    flow: FlowControl,
) -> Option<StateId> {
    let game = GameDefinitions::builtin();
    Some(match flow {
        FlowControl::Loop => first(class, label),
        FlowControl::Goto { label, offset } => (0..offset)
            .try_fold(first(class, label), |id, _| {
                game.state(id).map(|state| state.next)
            })?,
        FlowControl::Stop if label == StateLabel::Flash => StateId::LIGHT_DONE,
        FlowControl::Stop => StateId::NULL,
    })
}

fn shows(state: &State, states: &States, letter: u8) -> bool {
    let sprite = GameDefinitions::builtin().sprite(state.sprite).unwrap();
    (sprite.as_str(), state.frame + b'A', state.tics)
        == (states.sprite, letter, i32::from(states.tics))
        && (state.bright, state.fast, state.action)
            == (states.bright, states.fast, states.action)
}

/// What differs between a sequence and the numbered states it stands for.
fn differences(
    class: ActorClass,
    label: StateLabel,
    sequence: &StateSequence,
) -> Vec<String> {
    let game = GameDefinitions::builtin();
    let mut found = Vec::new();
    let mut id = first(class, label);
    let mut lines = sequence.states.iter().peekable();
    while let Some(states) = lines.next() {
        let mut letters = states.frames.bytes().peekable();
        while let Some(letter) = letters.next() {
            let state = game.state(id).unwrap();
            let at = format!("{class:?} {label:?} state {}", id.0);
            if !shows(state, states, letter) {
                found.push(format!("{at}: {state:?} is not {states:?}"));
            }
            let flow = match states.flow {
                _ if letters.peek().is_some() => None,
                Some(flow) => Some(flow),
                None => lines.peek().is_none().then_some(sequence.flow),
            };
            // Nothing follows a state that lasts forever.
            if let Some(flow) = flow.filter(|_| state.tics != -1) {
                let target = target(class, label, flow).unwrap();
                if state.next != target {
                    found.push(format!("{at}: {state:?} not to {target:?}"));
                }
            }
            id = state.next;
            // A line of its own after a jump follows in the table.
            if flow.is_some() && lines.peek().is_some() {
                id = StateId(id_after(state, game));
            }
        }
    }
    found
}

/// The number after that of `state`.
fn id_after(state: &State, game: &GameDefinitions) -> u32 {
    let at = game.states.iter().position(|it| std::ptr::eq(it, state));
    u32::try_from(at.unwrap() + 1).unwrap()
}

/// The written sequences of `class`, but for the picture of a weapon lying
/// in the world, which nothing reads.
fn written(class: ActorClass) -> Vec<(StateLabel, StateSequence)> {
    let weapon = class.definition().weapon.is_some();
    let mut sequences = labeled(class);
    sequences.retain(|&(label, _)| !(weapon && label == StateLabel::Spawn));
    sequences
}

fn classes() -> impl Iterator<Item = ActorClass> {
    rows(THINGS)
        .filter_map(|row| row.strip_prefix("thing "))
        .filter_map(|row| read::actor_class(row.split_whitespace().nth(2)?))
        .chain([
            ActorClass::Fist,
            ActorClass::Pistol,
            ActorClass::BrainExplosion,
        ])
}

#[test]
fn the_written_sequences_are_the_numbered_states() {
    let compared: BTreeSet<_> = classes().collect();
    // Every class there is, `DoomPlayer` being the last.
    assert_eq!(compared.len(), ActorClass::DoomPlayer as usize + 1);
    let found: Vec<_> = classes()
        .flat_map(|class| {
            written(class).into_iter().flat_map(move |(label, sequence)| {
                differences(class, label, &sequence)
            })
        })
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_label_is_absent_exactly_where_its_first_state_is_none() {
    let mut found = Vec::new();
    for class in classes() {
        let present: Vec<_> =
            written(class).into_iter().map(|(label, _)| label).collect();
        for label in [
            StateLabel::See,
            StateLabel::Melee,
            StateLabel::Missile,
            StateLabel::Pain,
            StateLabel::Death,
            StateLabel::XDeath,
            StateLabel::Raise,
            StateLabel::Select,
            StateLabel::Fire,
            StateLabel::Flash,
        ] {
            let numbered = first(class, label) != StateId::NULL;
            if numbered != present.contains(&label) {
                found.push(format!("{class:?} {label:?}"));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
