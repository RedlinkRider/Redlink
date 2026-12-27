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
    assert_eq!(name(StateId::CHAINGUN_FIRE), Some("CHAIN1"));
    assert_eq!(name(StateId::LESS_BLOOD), Some("BLOOD2"));
    assert_eq!(name(StateId::LEAST_BLOOD), Some("BLOOD3"));
    assert_eq!(name(StateId::PUNCH_PUFF), Some("PUFF3"));
    assert_eq!(name(StateId::VILE_HEAL), Some("VILE_HEAL1"));
    assert_eq!(name(StateId::BRAIN_EXPLODE), Some("BRAINEXPLODE1"));
    assert_eq!(name(StateId::GIBS), Some("GIBS"));
}

/// The states `F_CastTicker` names, by the lump each plays.
#[test]
fn the_cast_sounds_belong_to_the_states_the_original_names() {
    let expected = [
        ("DSDSHTGN", "PLAY_ATK1"),
        ("DSPISTOL", "POSS_ATK2"),
        ("DSSHOTGN", "SPOS_ATK2"),
        ("DSVILATK", "VILE_ATK2"),
        ("DSSKESWG", "SKEL_FIST2"),
        ("DSSKEPCH", "SKEL_FIST4"),
        ("DSSKEATK", "SKEL_MISS2"),
        ("DSFIRSHT", "FATT_ATK2 FATT_ATK5 FATT_ATK8"),
        ("DSSHOTGN", "CPOS_ATK2 CPOS_ATK3 CPOS_ATK4"),
        ("DSCLAW", "TROO_ATK3"),
        ("DSSGTATK", "SARG_ATK2"),
        ("DSFIRSHT", "HEAD_ATK2 BOSS_ATK2 BOS2_ATK2"),
        ("DSSKLATK", "SKULL_ATK2 PAIN_ATK3"),
        ("DSSHOTGN", "SPID_ATK2 SPID_ATK3"),
        ("DSPLASMA", "BSPI_ATK2"),
        ("DSRLAUNC", "CYBER_ATK2 CYBER_ATK4 CYBER_ATK6"),
    ];
    let expected: BTreeSet<_> = expected
        .into_iter()
        .flat_map(|(lump, names)| {
            names.split_whitespace().map(move |name| (name, lump))
        })
        .collect();
    let found: BTreeSet<_> = rows(STATES)
        .filter_map(|row| {
            let id = u32::try_from(number(row)).ok()?;
            let sound = crate::cast_sound(StateId(id))?;
            Some((row.split_whitespace().nth(1)?, sound.digital_lump()))
        })
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn sounds_vary_within_the_groups_the_original_names() {
    let game = GameDefinitions::builtin();
    let names = |group: &[super::SoundId]| -> Vec<_> {
        group.iter().filter_map(|&id| game.sound_lump(id)).collect()
    };
    let sounds = |class| game.actor(class).sounds;
    let zombie = sounds(ActorClass::ZombieMan);
    let imp = sounds(ActorClass::DoomImp);
    for (group, lumps) in [
        (zombie.see.sight_variants(), "DSPOSIT1 DSPOSIT2 DSPOSIT3"),
        (imp.see.sight_variants(), "DSBGSIT1 DSBGSIT2"),
        (zombie.death.death_variants(), "DSPODTH1 DSPODTH2 DSPODTH3"),
        (imp.death.death_variants(), "DSBGDTH1 DSBGDTH2"),
        (zombie.see.death_variants(), ""),
        (imp.death.sight_variants(), ""),
    ] {
        assert_eq!(names(group).join(" "), lumps);
    }
}

#[test]
fn a_state_belongs_to_the_label_that_leads_to_it() {
    let game = GameDefinitions::builtin();
    let label = |class, id| game.label(class, StateId(id));
    // The last walking state, and the shot after aiming.
    let zombie = ActorClass::ZombieMan;
    assert_eq!(label(zombie, 183), Some(StateLabel::See));
    assert_eq!(label(zombie, 185), Some(StateLabel::Missile));
    assert_eq!(label(zombie, 895), Some(StateLabel::Crush));
    // An imp's state is none of a zombieman's.
    assert_eq!(label(zombie, 442), None);
    // The chaingunner fires in a loop that never comes back to aiming.
    let gunner = ActorClass::ChaingunGuy;
    assert_eq!(label(gunner, 419), Some(StateLabel::Missile));
    assert_eq!(label(gunner, 442), None);
    let rifle = ActorClass::PlasmaRifle;
    assert_eq!(label(rifle, 1), Some(StateLabel::Flash));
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
    game.first_state(class, label).unwrap_or_default()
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
    (sprite, state.frame + b'A', state.tics)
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

/// What differs between the written properties of `class` and the table's.
fn property_differences(class: ActorClass) -> Vec<String> {
    let game = GameDefinitions::builtin();
    let written = class.definition();
    let read = game.actor(class);
    let lump = |id| game.sound_lump(id).map(crate::SoundEffect::Monster);
    let weapon = WeaponType::ALL.into_iter().find(|it| it.class() == class);
    let speed = |units: u8| {
        let scale = if written.flags.missile { 65_536 } else { 1 };
        i32::from(units) * scale
    };
    let mut found = Vec::new();
    let mut compare = |what: &str, written: String, read: String| {
        if written != read {
            found.push(format!("{class:?} {what}: {written}, table {read}"));
        }
    };
    macro_rules! same {
        ($what:literal, $written:expr, $read:expr) => {
            compare($what, format!("{:?}", $written), format!("{:?}", $read))
        };
    }
    same!("class", written.class, read.class);
    if let Some(weapon) = weapon {
        let read = game.weapon(weapon);
        let ammo = written.weapon.map(|it| (it.ammo_type, it.ammo_use));
        same!("ammo", ammo, Some((read.ammo_type, read.ammo_use)));
        return found;
    }
    same!("editor", written.editor_number, read.editor_number);
    same!("health", written.health, read.health);
    same!("radius", f64::from(written.radius), read.radius);
    same!("height", f64::from(written.height), read.height);
    same!("speed", speed(written.speed), read.speed);
    same!("fast", written.fast_speed.map(speed), read.fast_speed);
    same!("mass", written.mass, read.mass);
    same!("damage", written.damage, read.damage);
    same!("pain", written.pain_chance, read.pain_chance);
    same!("reaction", written.reaction_time, read.reaction_time);
    same!("chance", written.min_missile_chance, read.min_missile_chance);
    same!("near", written.melee_threshold, read.melee_threshold);
    same!("far", written.max_target_range, read.max_target_range);
    same!("flags", written.flags, read.flags);
    same!("drop", written.drop_item, read.drop_item);
    same!("see sound", class.sight_sound(), lump(read.sounds.see));
    same!("attack sound", class.attack_sound(), lump(read.sounds.attack));
    same!("pain sound", class.pain_sound(), lump(read.sounds.pain));
    same!("death sound", class.death_sound(), lump(read.sounds.death));
    same!("active sound", class.active_sound(), lump(read.sounds.active));
    found
}

#[test]
fn the_written_properties_are_those_of_the_table() {
    let found: Vec<_> = classes().flat_map(property_differences).collect();
    // The table is right in each. A_Chase plays an attack sound only before
    // a melee attack, which none of these three has. The brain's own action
    // functions play its sounds, and its explosion never hits as a missile.
    let expected = [
        "DoomPlayer pain sound: None, table Some(Monster(\"DSPLPAIN\"))",
        "DoomPlayer death sound: None, table Some(Monster(\"DSPLDETH\"))",
        "ZombieMan attack sound: None, table Some(Monster(\"DSPISTOL\"))",
        "LostSoul attack sound: None, table Some(Monster(\"DSSKLATK\"))",
        "SpiderMastermind attack sound: None, table Some(Monster(\"DSSHOTGN\"))",
        "CommanderKeen mass: 65535, table 10000000",
        "BossBrain mass: 65535, table 10000000",
        "BossBrain pain sound: None, table Some(Monster(\"DSBOSPN\"))",
        "BossBrain death sound: None, table Some(Monster(\"DSBOSDTH\"))",
        "BrainExplosion speed: 0, table 1310720",
        "BrainExplosion damage: 0, table 20",
    ];
    assert_eq!(found, expected);
}

#[test]
fn only_actors_answer_to_a_map_things_number() {
    for number in 0..=5000 {
        assert_eq!(
            GameDefinitions::builtin().map_actor(number).map(|it| it.class),
            crate::actors::doom_actor(number).map(|it| it.class),
            "{number}"
        );
    }
}
