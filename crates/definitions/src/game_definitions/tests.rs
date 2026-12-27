use std::collections::BTreeSet;

use super::read::{
    AMMUNITION, MUSIC, SOUNDS, SPRITES, STATES, THINGS, WEAPONS, rows,
};
use super::{Cheat, GameDefinitions, StateId};
use crate::actors::{ActionFunction, ActorClass, StateLabel, WeaponType};

fn number(row: &str) -> usize {
    row.split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn every_row_reads_and_is_numbered_in_order() {
    let game = GameDefinitions::builtin();
    for (table, first, read) in [
        (STATES, 0, game.states.len()),
        (SPRITES, 0, game.sprites.len()),
        (SOUNDS, 1, game.sounds.len()),
        (MUSIC, 1, game.music.len()),
        (AMMUNITION, 0, game.ammunition.len()),
        (WEAPONS, 0, game.weapons.len()),
    ] {
        let numbers: Vec<_> = rows(table).map(number).collect();
        assert_eq!(numbers, (first..read).collect::<Vec<_>>());
    }
    assert_eq!(game.cheats.len(), Cheat::ALL.len());
    assert_eq!(game.cheat_code(Cheat::AutomapReveal), "iddt");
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

#[test]
fn only_actors_answer_to_a_map_things_number() {
    let game = GameDefinitions::builtin();
    let found: Vec<_> =
        (0..=5000).filter(|&it| game.map_actor(it).is_some()).collect();
    let expected = [
        7, 9, 16, 23, 58, 64, 65, 66, 67, 68, 69, 71, 72, 84, 87, 88, 89, 2035,
        3001, 3002, 3003, 3004, 3005, 3006,
    ];
    assert_eq!(found, expected);
}

#[test]
fn every_named_class_has_the_number_of_its_thing() {
    let game = GameDefinitions::builtin();
    assert_eq!(game.things.len(), 144);
    for (number, thing) in (1..).zip(&game.things) {
        assert_eq!(thing.class.thing_number(), Some(number));
        assert_eq!(game.actor(thing.class), thing);
    }
    for class in
        [ActorClass::Fist, ActorClass::Pistol, ActorClass::BrainExplosion]
    {
        assert_eq!(game.actor(class).class, class);
    }
}

#[test]
fn no_map_holds_the_things_boom_and_mbf_add_yet() {
    let game = GameDefinitions::builtin();
    let found: Vec<_> = [888, 2016, 2017, 5001, 5002]
        .into_iter()
        .filter(|&number| game.map_thing(number).is_some())
        .collect();
    assert!(found.is_empty(), "{found:?}");
}
