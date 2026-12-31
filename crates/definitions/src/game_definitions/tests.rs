use std::collections::BTreeSet;

use super::read::{
    AMMUNITION, ID24_SOUNDS, ID24_SPRITES, ID24_STATES, ID24_THINGS, MUSIC,
    SOUNDS, SPRITES, STATES, THINGS, WEAPONS, row_number, rows,
};
use super::{AmmoType, Cheat, GameDefinitions, SoundId, SpriteId, StateId};
use crate::actors::{ActionFunction, ActorClass, StateLabel, WeaponType};

fn number(row: &str) -> usize {
    row.split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn every_row_reads_and_is_numbered_in_order() {
    let game = GameDefinitions::builtin();
    for (table, first, read) in [
        (STATES, 0, game.states.iter().count()),
        (SPRITES, 0, 144),
        (SOUNDS, 1, 114),
        (MUSIC, 1, game.music.iter().count()),
        (AMMUNITION, 0, game.ammunition.len()),
        (WEAPONS, 0, game.weapons.len()),
    ] {
        let numbers: Vec<_> = rows(table).map(number).collect();
        assert_eq!(numbers, (first..read).collect::<Vec<_>>());
    }
    assert_eq!(game.cheats.len(), Cheat::ALL.len());
    assert_eq!(game.cheat_code(Cheat::AutomapReveal), "iddt");
    assert_eq!(game.states.iter().count(), 1_076);
    // Those of DEHEXTRA have names from the start.
    assert_eq!(game.sprites.iter().count(), 144 + 100);
    assert_eq!(game.sprite(SpriteId(244)), Some("SP99"));
    assert_eq!(game.sound_lump(SoundId(699)), Some("DSFRE199"));
    assert_eq!(game.weapons.len(), 9);
    let with_id24 = GameDefinitions::with_id24();
    assert_eq!(with_id24.weapons.len(), WeaponType::ALL.len());
    assert_eq!(with_id24.ammunition.len(), AmmoType::ALL.len());
    assert!(game.states().all(|it| game.state(it.next).is_some()));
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
fn every_row_of_id24_reads_and_what_it_names_exists() {
    let (doom, game) =
        (GameDefinitions::builtin(), GameDefinitions::with_id24());
    let added = |id24: usize, doom: usize| id24 - doom;
    assert_eq!(rows(ID24_STATES).count(), 465);
    assert_eq!(added(game.states().count(), doom.states().count()), 465);
    assert_eq!(rows(ID24_SPRITES).count(), 44);
    let sprites =
        added(game.sprites.iter().count(), doom.sprites.iter().count());
    assert_eq!(sprites, 44);
    assert_eq!(rows(ID24_SOUNDS).count(), 37);
    let sounds = added(game.sounds.iter().count(), doom.sounds.iter().count());
    assert_eq!(sounds, 37);
    let things = added(game.things.iter().count(), doom.things.iter().count());
    assert_eq!(things, 61);
    // An unread one would leave a state without its action function.
    let unknown = rows(ID24_STATES)
        .filter_map(|row| row.split_whitespace().nth(6))
        .find(|&it| it != "-" && ActionFunction::from_name(it).is_none());
    assert_eq!(unknown, None);
    // Arguments with such a number stand for a thing, a state or a sound.
    let arguments = rows(ID24_STATES)
        .filter_map(|row| row.split_once("args=")?.1.split(',').next())
        .chain(rows(ID24_THINGS).flat_map(|row| {
            let values = row.split_whitespace();
            values.filter_map(|it| it.strip_prefix("rip_sound="))
        }))
        .filter_map(row_number)
        .filter(|number| (0x9000_0000..0x9001_0000).contains(number));
    for number in arguments {
        let known = game.thing(number).is_some()
            || game.state(StateId(number)).is_some()
            || game.sound_lump(SoundId(number)).is_some();
        assert!(known, "{}", number.cast_signed());
    }
}

#[test]
fn id24_s_rows_keep_their_marks_and_arguments() {
    let game = GameDefinitions::with_id24();
    // The ghoul throws its ball from below its middle.
    let state = game.state(StateId((-1_879_048_138_i32).cast_unsigned()));
    let state = state.unwrap();
    assert_eq!((state.bright, state.fast, state.tics), (true, false, 4));
    assert_eq!(state.action, Some(ActionFunction::MonsterProjectile));
    let arguments = [0, 1, 4, 5].map(|it| state.arguments.get(it));
    let ball = Some(-1_879_048_180);
    assert_eq!(arguments, [ball, Some(0), Some(-524_288), None]);
    // The shocktrooper runs faster on Nightmare.
    let trooper = game.map_thing(0x9003).unwrap();
    assert!(game.state(trooper.states.see).unwrap().fast);
    let tyrant = game.map_thing(0x9005).unwrap();
    assert_eq!(
        (tyrant.groups.infighting, tyrant.groups.splash),
        (None, Some(2))
    );
    assert!(tyrant.flags.count_kill);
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
    let expected = ["BetaSkullAttack", "FireOldBFG", "Stop"];
    assert_eq!(unknown, BTreeSet::from(expected));
}

#[test]
fn only_actors_answer_to_a_map_things_number() {
    let game = GameDefinitions::builtin();
    let found: Vec<_> =
        (0..=5000).filter(|&it| game.map_actor(it).is_some()).collect();
    let expected = [
        7, 9, 16, 23, 58, 64, 65, 66, 67, 68, 69, 71, 72, 84, 87, 88, 89, 888,
        2035, 3001, 3002, 3003, 3004, 3005, 3006,
    ];
    assert_eq!(found, expected);
}

#[test]
fn every_named_class_has_the_number_of_its_thing() {
    let game = GameDefinitions::builtin();
    assert_eq!(game.things.iter().count(), 144);
    for (number, thing) in game.things.iter() {
        let own = thing.class.thing_number();
        assert_eq!(own, u32::try_from(number).ok());
        assert_eq!(game.actor(thing.class), thing);
    }
    for class in
        [ActorClass::Fist, ActorClass::Pistol, ActorClass::BrainExplosion]
    {
        assert_eq!(game.actor(class).class, class);
    }
}

#[test]
fn weapons_and_ammunition_are_found_by_their_own_numbers() {
    let mut game = GameDefinitions::with_id24().clone();
    game.add_weapon(100).unwrap();
    game.add_ammo(200).unwrap();
    for weapon in game.weapon_types() {
        let number = game.weapon_number(weapon).unwrap();
        assert_eq!(game.weapon_numbered(number), Some(weapon));
    }
    for kind in game.ammo_types() {
        let number = game.ammo_number(kind).unwrap();
        assert_eq!(game.ammo_numbered(number), Some(kind));
    }
    // Doom has neither ID24's weapons nor its fuel.
    let game = GameDefinitions::builtin();
    assert_eq!(game.weapon_number(WeaponType::Incinerator), None);
    assert_eq!(game.weapon_number(WeaponType::Added(0)), None);
    assert_eq!(game.ammo_number(AmmoType::Fuel), None);
}
