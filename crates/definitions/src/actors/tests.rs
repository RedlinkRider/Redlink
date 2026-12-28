use super::{
    ActionFunction, ActorClass, ActorFlags, AmmoType, Mbf21Flag, Mbf21Flags,
    StateLabel, WeaponType,
};
use crate::{ActorDefinition, GameDefinitions, State, StateId};

fn spawned_classes(class: ActorClass) -> Vec<ActorClass> {
    GameDefinitions::builtin().spawned_classes(class)
}

fn actor(class: ActorClass) -> &'static ActorDefinition {
    GameDefinitions::builtin().actor(class)
}

/// The states of `class` under `label`, once each.
fn states(class: ActorClass, label: StateLabel) -> Vec<&'static State> {
    let game = GameDefinitions::builtin();
    let first = game.first_state(class, label);
    let mut ids = Vec::new();
    let mut next = first;
    while let Some(id) = next.filter(|id| {
        *id != StateId::NULL
            && !ids.contains(id)
            && game.label(class, *id) == Some(label)
    }) {
        ids.push(id);
        next = game.state(id).map(|state| state.next);
    }
    ids.into_iter().filter_map(|id| game.state(id)).collect()
}

fn letters(states: &[&State]) -> String {
    states.iter().filter_map(|state| state.frame_letter()).collect()
}

fn steps(states: &[&State]) -> Vec<(i32, Option<ActionFunction>)> {
    states.iter().map(|state| (state.tics, state.action)).collect()
}

const MISSILES: [ActorClass; 9] = [
    ActorClass::DoomImpBall,
    ActorClass::CacodemonBall,
    ActorClass::BaronBall,
    ActorClass::Rocket,
    ActorClass::PlasmaBall,
    ActorClass::BfgBall,
    ActorClass::ArachnotronPlasma,
    ActorClass::FatShot,
    ActorClass::RevenantTracer,
];

#[test]
fn missiles_fly_and_no_map_places_them() {
    for class in MISSILES {
        assert!(actor(class).flags.missile, "{class:?}");
        assert!(actor(class).editor_number.is_none(), "{class:?}");
    }
}

#[test]
fn monsters_look_when_spawned_and_can_attack() {
    for number in [
        3004, 9, 3001, 3002, 58, 3005, 3003, 3006, 7, 16, 65, 69, 84, 68, 67,
        71, 66, 64,
    ] {
        let class = GameDefinitions::builtin().map_actor(number).unwrap().class;
        let first = states(class, StateLabel::Spawn)[0];
        assert_eq!(first.action, Some(ActionFunction::Look), "{class:?}");
        assert!(!states(class, StateLabel::See).is_empty(), "{class:?}");
        let attacks = [StateLabel::Melee, StateLabel::Missile]
            .map(|label| states(class, label).len());
        assert_ne!(attacks, [0, 0], "{class:?}");
    }
}

#[test]
fn commander_keen_and_the_boss_brain_never_wake_or_attack() {
    for class in [ActorClass::CommanderKeen, ActorClass::BossBrain] {
        let spawn = states(class, StateLabel::Spawn);
        assert_eq!(steps(&spawn), [(-1, None)], "{class:?}");
        for label in [StateLabel::See, StateLabel::Melee, StateLabel::Missile] {
            assert!(states(class, label).is_empty(), "{class:?} {label:?}");
        }
    }
}

#[test]
fn boss_spit_spits_spawn_shots_that_bring_monsters() {
    let spawned = spawned_classes(ActorClass::BossSpit);
    assert!(spawned.contains(&ActorClass::SpawnShot));
    assert!(spawned.contains(&ActorClass::SpawnFire));
    // The brought monsters' own missiles and spawns are included too.
    for class in [
        ActorClass::Revenant,
        ActorClass::RevenantTracerSmoke,
        ActorClass::FatShot,
        ActorClass::LostSoul,
        ActorClass::ArchvileFire,
    ] {
        assert!(spawned.contains(&class), "{class:?}");
    }
    let shot = actor(ActorClass::SpawnShot);
    assert!(shot.flags.missile && shot.flags.no_clip);
    assert!(actor(ActorClass::BossTarget).flags.no_sector);
}

#[test]
fn bosses_call_boss_death_on_their_last_state() {
    for class in [
        ActorClass::BaronOfHell,
        ActorClass::SpiderMastermind,
        ActorClass::Cyberdemon,
        ActorClass::Arachnotron,
        ActorClass::Fatso,
    ] {
        let last = steps(&states(class, StateLabel::Death)).pop();
        let expected = (-1, Some(ActionFunction::BossDeath));
        assert_eq!(last, Some(expected), "{class:?}");
    }
}

#[test]
fn spawned_classes_name_the_missiles_monsters_fire() {
    let spawned = spawned_classes;
    assert_eq!(spawned(ActorClass::DoomImp), [ActorClass::DoomImpBall]);
    assert_eq!(spawned(ActorClass::BaronOfHell), [ActorClass::BaronBall]);
    assert_eq!(spawned(ActorClass::HellKnight), [ActorClass::BaronBall]);
    assert_eq!(spawned(ActorClass::Cyberdemon), [ActorClass::Rocket]);
    assert_eq!(
        spawned(ActorClass::Arachnotron),
        [ActorClass::ArachnotronPlasma]
    );
    assert_eq!(spawned(ActorClass::Fatso), [ActorClass::FatShot]);
    assert_eq!(spawned(ActorClass::PainElemental), [ActorClass::LostSoul]);
    assert_eq!(spawned(ActorClass::BossBrain), [ActorClass::BrainExplosion]);
    assert_eq!(
        spawned(ActorClass::Revenant),
        [
            ActorClass::RevenantTracer,
            ActorClass::BulletPuff,
            ActorClass::RevenantTracerSmoke
        ]
    );
    assert_eq!(
        spawned(ActorClass::RevenantTracer),
        [ActorClass::BulletPuff, ActorClass::RevenantTracerSmoke]
    );
    assert_eq!(spawned(ActorClass::RocketLauncher), [ActorClass::Rocket]);
    assert_eq!(spawned(ActorClass::PlasmaRifle), [ActorClass::PlasmaBall]);
    assert_eq!(
        spawned(ActorClass::Bfg9000),
        [ActorClass::BfgBall, ActorClass::BfgExtra]
    );
    let mut plain = MISSILES.iter().filter(|&&class| {
        !matches!(class, ActorClass::RevenantTracer | ActorClass::BfgBall)
    });
    assert!(plain.all(|&class| spawned(class).is_empty()));
}

#[test]
fn hitscan_attackers_and_weapons_spawn_bullet_puffs_and_blood() {
    let effects = [ActorClass::BulletPuff, ActorClass::Blood];
    for class in [
        ActorClass::ZombieMan,
        ActorClass::ShotgunGuy,
        ActorClass::ChaingunGuy,
        ActorClass::WolfensteinSS,
        ActorClass::Pistol,
        ActorClass::Shotgun,
        ActorClass::Chaingun,
        ActorClass::Chainsaw,
        ActorClass::SuperShotgun,
    ] {
        let spawned = spawned_classes(class);
        assert!(effects.iter().all(|effect| spawned.contains(effect)));
    }
    for effect in effects.map(actor) {
        assert!(effect.editor_number.is_none());
        assert!(effect.flags.no_blockmap && !effect.flags.shootable);
    }
}

#[test]
fn raised_monsters_play_their_death_backward_then_chase() {
    let game = GameDefinitions::builtin();
    for (class, frames, tics) in [
        (ActorClass::Demon, "NMLKJI", 5),
        (ActorClass::Spectre, "NMLKJI", 5),
        (ActorClass::Cacodemon, "LKJIHG", 8),
        (ActorClass::BaronOfHell, "ONMLKJI", 8),
        (ActorClass::HellKnight, "ONMLKJI", 8),
        (ActorClass::Arachnotron, "PONMLKJ", 5),
        (ActorClass::Fatso, "RQPONMLK", 5),
        (ActorClass::PainElemental, "MLKJIH", 8),
        (ActorClass::Revenant, "QPONML", 5),
    ] {
        let raise = states(class, StateLabel::Raise);
        assert_eq!(letters(&raise), frames, "{class:?}");
        assert!(raise.iter().all(|it| it.tics == tics), "{class:?}");
        let next = raise.last().and_then(|last| game.label(class, last.next));
        assert_eq!(next, Some(StateLabel::See), "{class:?}");
    }
}

/// The demon and the spectre share the original's `S_SARG` states, so a patch
/// to one of them changes both.
#[test]
fn the_demon_and_the_spectre_go_through_the_same_states() {
    use ActionFunction::{
        Chase, FaceTarget, Fall, Look, Pain, SargAttack, Scream,
    };

    let bite = [(8, Some(FaceTarget)), (8, Some(FaceTarget))];
    let expected = [
        (StateLabel::Spawn, "AB", vec![(10, Some(Look)); 2]),
        (StateLabel::See, "AABBCCDD", vec![(2, Some(Chase)); 8]),
        (
            StateLabel::Melee,
            "EFG",
            bite.into_iter().chain([(8, Some(SargAttack))]).collect(),
        ),
        (StateLabel::Pain, "HH", vec![(2, None), (2, Some(Pain))]),
        (
            StateLabel::Death,
            "IJKLMN",
            vec![
                (8, None),
                (8, Some(Scream)),
                (4, None),
                (4, Some(Fall)),
                (4, None),
                (-1, None),
            ],
        ),
        (StateLabel::Raise, "NMLKJI", vec![(5, None); 6]),
    ];
    for class in [ActorClass::Demon, ActorClass::Spectre] {
        for (label, frames, expected) in &expected {
            let found = states(class, *label);
            assert_eq!(letters(&found), *frames, "{class:?} {label:?}");
            assert_eq!(steps(&found), *expected, "{class:?} {label:?}");
        }
        for label in [StateLabel::Missile, StateLabel::XDeath] {
            assert!(states(class, label).is_empty(), "{class:?} {label:?}");
        }
    }
    assert_eq!(
        actor(ActorClass::Demon).states,
        actor(ActorClass::Spectre).states
    );
}

#[test]
fn the_chaingunner_s_refire_state_is_not_bright() {
    let missile = states(ActorClass::ChaingunGuy, StateLabel::Missile);
    let bright: Vec<_> = missile.iter().map(|state| state.bright).collect();
    assert_eq!(bright, [false, true, true, false]);
}

#[test]
fn the_cacodemon_bites_from_its_missile_states_only() {
    let cacodemon = ActorClass::Cacodemon;
    assert!(states(cacodemon, StateLabel::Melee).is_empty());
    assert!(!states(cacodemon, StateLabel::Missile).is_empty());
}

#[test]
fn puffs_and_fog_flash_and_blood_runs_backward() {
    let looks = |class| {
        let spawn = states(class, StateLabel::Spawn);
        let bright: Vec<_> = spawn.iter().map(|it| it.bright).collect();
        (letters(&spawn), bright, spawn[0].tics)
    };
    let puff = vec![true, false, false, false];
    assert_eq!(looks(ActorClass::BulletPuff), ("ABCD".to_owned(), puff, 4));
    let blood = ("CBA".to_owned(), vec![false; 3], 8);
    assert_eq!(looks(ActorClass::Blood), blood);
    let (frames, bright, tics) = looks(ActorClass::TeleportFog);
    assert_eq!((frames.len(), bright, tics), (12, vec![true; 12], 6));
    assert!(actor(ActorClass::BulletPuff).flags.no_gravity);
    assert!(!actor(ActorClass::Blood).flags.no_gravity);
}

#[test]
fn guns_use_one_round_and_flash_brightly() {
    let game = GameDefinitions::builtin();
    let pistol = states(ActorClass::Pistol, StateLabel::Fire);
    let expected = [
        (4, None),
        (6, Some(ActionFunction::FirePistol)),
        (4, None),
        (5, Some(ActionFunction::ReFire)),
    ];
    assert_eq!(steps(&pistol), expected);
    for (weapon, ammo) in [
        (WeaponType::Pistol, AmmoType::Bullets),
        (WeaponType::Shotgun, AmmoType::Shells),
        (WeaponType::Chaingun, AmmoType::Bullets),
    ] {
        let read = game.weapon(weapon);
        assert_eq!((read.ammo_type, read.ammo_use), (Some(ammo), 1));
        let flash = states(weapon.class(), StateLabel::Flash);
        // The last one turns the light off.
        let (off, lit) = flash.split_last().unwrap();
        assert_eq!(off.action, Some(ActionFunction::Light0));
        assert!(!lit.is_empty() && lit.iter().all(|it| it.bright));
    }
}

#[test]
fn every_flag_survives_being_saved_as_a_number() {
    let game = GameDefinitions::builtin();
    let one = |bit: u32| ActorFlags::default().with_bits(1 << bit);
    let mbf21 = Mbf21Flags::from_bits(Mbf21Flag::Rip.bit());
    let ripper = ActorFlags { mbf21, ..ActorFlags::default() };
    let of_class = |class| game.actor(class).flags;
    for flags in (0..32).map(one).chain([
        ripper,
        of_class(ActorClass::Cyberdemon),
        of_class(ActorClass::Cacodemon),
    ]) {
        assert_eq!(ActorFlags::from(u64::from(flags)), flags);
    }
    assert_eq!(u64::from(one(18)), 0x4_0000);
}
