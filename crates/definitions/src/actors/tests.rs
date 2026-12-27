use super::{
    ActionFunction, ActorClass, AmmoType, FlowControl, StateLabel,
    StateSequence, doom::doom_actor,
};

fn spawned_classes(class: ActorClass) -> Vec<ActorClass> {
    crate::GameDefinitions::builtin().spawned_classes(class)
}

const DOOM_MONSTERS: [u16; 22] = [
    3004, 9, 3001, 3002, 58, 3005, 3003, 3006, 7, 16, 65, 69, 84, 68, 67, 71,
    66, 72, 64, 88, 89, 87,
];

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

pub(crate) fn labeled(class: ActorClass) -> Vec<(StateLabel, StateSequence)> {
    let s = class.definition().states;
    [
        (StateLabel::Spawn, Some(s.spawn)),
        (StateLabel::See, s.see),
        (StateLabel::Melee, s.melee),
        (StateLabel::Missile, s.missile),
        (StateLabel::Pain, s.pain),
        (StateLabel::Death, s.death),
        (StateLabel::XDeath, s.xdeath),
        (StateLabel::Raise, s.raise),
        (StateLabel::Heal, s.heal),
    ]
    .into_iter()
    .chain(class.definition().weapon.into_iter().flat_map(|weapon| {
        let w = weapon.states;
        [
            (StateLabel::Select, Some(w.select)),
            (StateLabel::Deselect, Some(w.deselect)),
            (StateLabel::Ready, Some(w.ready)),
            (StateLabel::Fire, Some(w.fire)),
            (StateLabel::Flash, w.flash),
        ]
    }))
    .filter_map(|(label, sequence)| sequence.map(|sequence| (label, sequence)))
    .collect()
}

fn state_count(sequence: StateSequence) -> usize {
    sequence.states.iter().map(|states| states.frames.len()).sum()
}

fn assert_well_formed(class: ActorClass) {
    let labeled = labeled(class);
    for (_, sequence) in &labeled {
        assert!(state_count(*sequence) > 0, "{class:?}");
        for states in sequence.states {
            assert_eq!(states.sprite.len(), 4);
            assert!(states.sprite.bytes().all(|b| b.is_ascii_alphanumeric()));
            assert!(!states.frames.is_empty());
            assert!(states.frames.bytes().all(|b| {
                b.is_ascii_uppercase() || matches!(b, b'[' | b'\\' | b']')
            }));
            assert!(states.tics >= -1, "{class:?}");
        }
        if let FlowControl::Goto { label, offset } = sequence.flow {
            let target = labeled.iter().find(|(l, _)| *l == label);
            assert!(
                target.is_some_and(|(_, t)| usize::from(offset) < state_count(*t)),
                "{class:?} jumps to {label:?}+{offset}"
            );
        }
    }
}

#[test]
fn every_doom_monster_is_defined_once() {
    for editor_number in DOOM_MONSTERS {
        let actor = doom_actor(editor_number);
        assert_eq!(
            actor.and_then(|actor| actor.editor_number),
            Some(editor_number)
        );
        assert_eq!(
            actor.map(|actor| actor.class.definition().editor_number),
            Some(Some(editor_number))
        );
    }
    assert!(doom_actor(1).is_none());
}

#[test]
fn every_state_sequence_is_well_formed() {
    for editor_number in DOOM_MONSTERS {
        let Some(actor) = doom_actor(editor_number) else {
            panic!("missing {editor_number}");
        };
        assert_well_formed(actor.class);
    }
    assert_well_formed(ActorClass::ExplosiveBarrel);
    for class in MISSILES {
        assert_well_formed(class);
        assert!(class.definition().flags.missile);
        assert!(class.definition().editor_number.is_none());
    }
}

#[test]
fn monsters_look_when_spawned_and_can_attack() {
    for editor_number in
        DOOM_MONSTERS.into_iter().filter(|&n| !matches!(n, 72 | 87 | 88 | 89))
    {
        let Some(actor) = doom_actor(editor_number) else {
            panic!("missing {editor_number}");
        };
        let first = actor.states.spawn.states.first().and_then(|s| s.action);
        assert_eq!(first, Some(ActionFunction::Look));
        assert!(actor.states.see.is_some());
        assert!(actor.states.melee.is_some() || actor.states.missile.is_some());
    }
}

#[test]
fn commander_keen_never_wakes_or_attacks() {
    let keen = ActorClass::CommanderKeen.definition();
    let spawn = keen.states.spawn.states;
    assert!(
        matches!(spawn, [only] if only.tics == -1 && only.action.is_none())
    );
    assert!(keen.states.see.is_none());
    assert!(keen.states.melee.is_none() && keen.states.missile.is_none());
}

#[test]
fn the_boss_brain_never_wakes_or_attacks() {
    let brain = ActorClass::BossBrain.definition();
    assert!(
        matches!(brain.states.spawn.states, [only] if only.action.is_none())
    );
    assert!(brain.states.see.is_none());
    assert!(brain.states.melee.is_none() && brain.states.missile.is_none());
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
    let shot = ActorClass::SpawnShot.definition();
    assert!(shot.flags.missile && shot.flags.no_clip);
    assert!(ActorClass::BossTarget.definition().flags.no_sector);
}

#[test]
fn bosses_call_boss_death_on_their_last_state() {
    for editor_number in [3003, 7, 16, 68, 67] {
        let last = doom_actor(editor_number)
            .and_then(|actor| actor.states.death)
            .and_then(|death| death.states.last())
            .map(|states| (states.tics, states.action));
        assert_eq!(last, Some((-1, Some(ActionFunction::BossDeath))));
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
    for effect in effects {
        assert_well_formed(effect);
        let definition = effect.definition();
        assert!(definition.editor_number.is_none());
        assert!(definition.flags.no_blockmap && !definition.flags.shootable);
    }
}

#[test]
fn raised_monsters_play_their_death_backward_then_chase() {
    for (class, frames, tics, see_offset) in [
        (ActorClass::Demon, "NMLKJI", 5, 0),
        (ActorClass::Spectre, "NMLKJI", 5, 0),
        (ActorClass::Cacodemon, "LKJIHG", 8, 0),
        (ActorClass::BaronOfHell, "ONMLKJI", 8, 0),
        (ActorClass::HellKnight, "ONMLKJI", 8, 0),
        (ActorClass::Arachnotron, "PONMLKJ", 5, 1),
        (ActorClass::Fatso, "RQPONMLK", 5, 0),
        (ActorClass::PainElemental, "MLKJIH", 8, 0),
        (ActorClass::Revenant, "QPONML", 5, 0),
    ] {
        let raise = class.definition().states.raise.unwrap();
        let [states] = raise.states else { panic!("{class:?}") };
        assert_eq!((states.frames, states.tics), (frames, tics), "{class:?}");
        assert_eq!(
            raise.flow,
            FlowControl::Goto { label: StateLabel::See, offset: see_offset },
            "{class:?}"
        );
    }
}

/// The demon and the spectre share the original's `S_SARG` states, so a patch
/// to one of them changes both.
#[test]
fn the_demon_and_the_spectre_go_through_the_same_states() {
    use ActionFunction::{
        Chase, FaceTarget, Fall, Look, Pain, SargAttack, Scream,
    };

    let expected = [
        (StateLabel::Spawn, "AB", vec![(10, Some(Look)); 2]),
        (StateLabel::See, "AABBCCDD", vec![(2, Some(Chase)); 8]),
        (
            StateLabel::Melee,
            "EFG",
            vec![
                (8, Some(FaceTarget)),
                (8, Some(FaceTarget)),
                (8, Some(SargAttack)),
            ],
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
        let found: Vec<_> = labeled(class)
            .into_iter()
            .map(|(label, sequence)| {
                let states = sequence.states.iter();
                let frames: String = states.clone().map(|s| s.frames).collect();
                let steps: Vec<_> = states
                    .flat_map(|s| s.frames.chars().map(|_| (s.tics, s.action)))
                    .collect();
                (label, frames, steps)
            })
            .collect();
        let expected = expected.clone();
        let expected = expected.map(|(l, f, steps)| (l, f.to_owned(), steps));
        assert_eq!(found, expected, "{class:?}");
    }
}

#[test]
fn the_chaingunner_s_refire_state_is_not_bright() {
    let missile = ActorClass::ChaingunGuy.definition().states.missile;
    let bright = missile.unwrap().states.iter().map(|states| states.bright);
    assert_eq!(bright.collect::<Vec<_>>(), [false, true, false]);
}

#[test]
fn the_cacodemon_bites_from_its_missile_states_only() {
    let states = &ActorClass::Cacodemon.definition().states;
    assert!(states.melee.is_none());
    assert!(states.missile.is_some());
}

#[test]
fn actors_that_die_share_the_gibs_crush_state() {
    let crush = ActorClass::ZombieMan.definition().states.crush();
    let states = crush.map(|crush| crush.states);
    assert!(states.is_some_and(|states| {
        matches!(states, [gibs] if gibs.sprite == "POL5" && gibs.tics == -1)
    }));
    assert_eq!(ActorClass::Cyberdemon.definition().states.crush(), crush);
    assert!(ActorClass::BulletPuff.definition().states.crush().is_none());
}

#[test]
fn teleport_fog_flashes_brightly_and_vanishes() {
    let fog = ActorClass::TeleportFog;
    assert_well_formed(fog);
    let spawn = fog.definition().states.spawn;
    assert_eq!(state_count(spawn), 12);
    assert_eq!(spawn.flow, FlowControl::Stop);
    assert!(spawn.states.iter().all(|s| s.bright && s.tics == 6));
    assert!(fog.definition().flags.no_blockmap);
}

#[test]
fn puffs_flash_their_first_frame_and_blood_runs_backward() {
    let frames = |class: ActorClass| -> Vec<_> {
        class
            .definition()
            .states
            .spawn
            .states
            .iter()
            .flat_map(|states| {
                states
                    .frames
                    .chars()
                    .map(|frame| (frame, states.tics, states.bright))
            })
            .collect()
    };
    assert_eq!(
        frames(ActorClass::BulletPuff),
        [('A', 4, true), ('B', 4, false), ('C', 4, false), ('D', 4, false)]
    );
    assert_eq!(
        frames(ActorClass::Blood),
        [('C', 8, false), ('B', 8, false), ('A', 8, false)]
    );
    assert!(ActorClass::BulletPuff.definition().flags.no_gravity);
    assert!(!ActorClass::Blood.definition().flags.no_gravity);
}

#[test]
fn the_pistol_fires_one_bullet_and_flashes_brightly() {
    assert_well_formed(ActorClass::Pistol);
    let pistol = ActorClass::Pistol.definition();
    assert!(pistol.editor_number.is_none());
    let Some(weapon) = pistol.weapon else { panic!("pistol is a weapon") };
    assert_eq!(weapon.ammo_type, Some(AmmoType::Bullets));
    assert_eq!(weapon.ammo_use, 1);
    let fire: Vec<_> =
        weapon.states.fire.states.iter().map(|s| (s.tics, s.action)).collect();
    assert_eq!(
        fire,
        [
            (4, None),
            (6, Some(ActionFunction::FirePistol)),
            (4, None),
            (5, Some(ActionFunction::ReFire)),
        ]
    );
    assert_eq!(
        weapon.states.fire.flow,
        FlowControl::Goto { label: StateLabel::Ready, offset: 0 }
    );
    let flash = weapon.states.flash.map(|flash| flash.states);
    assert!(flash.is_some_and(|states| states.iter().all(|s| s.bright)));
}

#[test]
fn the_shotgun_and_chaingun_flash_in_two_brightening_steps() {
    for (class, ammo) in [
        (ActorClass::Shotgun, AmmoType::Shells),
        (ActorClass::Chaingun, AmmoType::Bullets),
    ] {
        assert_well_formed(class);
        let Some(weapon) = class.definition().weapon else { panic!() };
        assert_eq!((weapon.ammo_type, weapon.ammo_use), (Some(ammo), 1));
        let flash = weapon.states.flash.map(|flash| flash.states);
        let actions: Vec<_> =
            flash.into_iter().flatten().map(|s| (s.bright, s.action)).collect();
        assert_eq!(
            actions,
            [
                (true, Some(ActionFunction::Light1)),
                (true, Some(ActionFunction::Light2))
            ]
        );
    }
}
