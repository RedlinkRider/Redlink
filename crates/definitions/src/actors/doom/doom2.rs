//! Doom II monsters.

use super::super::ActionFunction::{
    BabyMetal, BossDeath, BrainAwake, BrainDie, BrainPain, BrainScream,
    BrainSpit, BruisAttack, BspiAttack, CPosAttack, CPosRefire, Chase,
    FaceTarget, Fall, FatAttack1, FatAttack2, FatAttack3, FatRaise, Fire,
    FireCrackle, KeenDie, Look, Pain, PainAttack, PainDie, Scream, SkelFist,
    SkelMissile, SkelWhoosh, SpawnFly, SpawnSound, SpidRefire, StartFire,
    Tracer, VileAttack, VileChase, VileStart, VileTarget, XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorFlags, ActorStates, BARON_OF_HELL,
    BULLET_PUFF, CLIP, DOOM_IMP_BALL, FLYING_MONSTER, LOOP, MONSTER, NO_FLAGS,
    SEE, STOP, ZOMBIEMAN, a, goto, lit, s, seq,
};
use crate::actors::{StateLabel, StateSequence};

const CHAINGUN: u16 = 2002;

pub(super) const CHAINGUN_GUY: ActorDefinition = ActorDefinition {
    class: ActorClass::ChaingunGuy,
    editor_number: Some(65),
    health: 70,
    pain_chance: 170,
    drop_item: Some(CHAINGUN),
    states: ActorStates {
        spawn: spawn!("CPOS"),
        see: see!("CPOS", 3),
        melee: None,
        missile: Some(seq(
            &[
                s("CPOS", "E", 10, a(FaceTarget)),
                lit("CPOS", "FE", 4, a(CPosAttack)),
                s("CPOS", "F", 1, a(CPosRefire)),
            ],
            goto(StateLabel::Missile, 1),
        )),
        pain: pain!("CPOS", "G", 3),
        death: Some(seq(
            &[
                s("CPOS", "H", 5, None),
                s("CPOS", "I", 5, a(Scream)),
                s("CPOS", "J", 5, a(Fall)),
                s("CPOS", "KLM", 5, None),
                s("CPOS", "N", -1, None),
            ],
            STOP,
        )),
        xdeath: Some(seq(
            &[
                s("CPOS", "O", 5, None),
                s("CPOS", "P", 5, a(XScream)),
                s("CPOS", "Q", 5, a(Fall)),
                s("CPOS", "RS", 5, None),
                s("CPOS", "T", -1, None),
            ],
            STOP,
        )),
        raise: Some(seq(&[s("CPOS", "NMLKJIH", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

const HELL_KNIGHT_ATTACK: StateSequence = seq(
    &[s("BOS2", "EF", 8, a(FaceTarget)), s("BOS2", "G", 8, a(BruisAttack))],
    SEE,
);

pub(super) const HELL_KNIGHT: ActorDefinition = ActorDefinition {
    class: ActorClass::HellKnight,
    editor_number: Some(69),
    health: 500,
    states: ActorStates {
        spawn: spawn!("BOS2"),
        see: see!("BOS2", 3),
        melee: Some(HELL_KNIGHT_ATTACK),
        missile: Some(HELL_KNIGHT_ATTACK),
        pain: pain!("BOS2", "H", 2),
        death: Some(seq(
            &[
                s("BOS2", "I", 8, None),
                s("BOS2", "J", 8, a(Scream)),
                s("BOS2", "K", 8, None),
                s("BOS2", "L", 8, a(Fall)),
                s("BOS2", "MN", 8, None),
                s("BOS2", "O", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("BOS2", "ONMLKJI", 8, None)], SEE)),
        heal: None,
    },
    ..BARON_OF_HELL
};

pub(super) const WOLFENSTEIN_SS: ActorDefinition = ActorDefinition {
    class: ActorClass::WolfensteinSS,
    editor_number: Some(84),
    health: 50,
    pain_chance: 170,
    drop_item: Some(CLIP),
    states: ActorStates {
        spawn: spawn!("SSWV"),
        see: see!("SSWV", 3),
        melee: None,
        missile: Some(seq(
            &[
                s("SSWV", "EF", 10, a(FaceTarget)),
                lit("SSWV", "G", 4, a(CPosAttack)),
                s("SSWV", "F", 6, a(FaceTarget)),
                lit("SSWV", "G", 4, a(CPosAttack)),
                s("SSWV", "F", 1, a(CPosRefire)),
            ],
            goto(StateLabel::Missile, 1),
        )),
        pain: pain!("SSWV", "H", 3),
        death: Some(seq(
            &[
                s("SSWV", "I", 5, None),
                s("SSWV", "J", 5, a(Scream)),
                s("SSWV", "K", 5, a(Fall)),
                s("SSWV", "L", 5, None),
                s("SSWV", "M", -1, None),
            ],
            STOP,
        )),
        xdeath: Some(seq(
            &[
                s("SSWV", "N", 5, None),
                s("SSWV", "O", 5, a(XScream)),
                s("SSWV", "P", 5, a(Fall)),
                s("SSWV", "QRSTU", 5, None),
                s("SSWV", "V", -1, None),
            ],
            STOP,
        )),
        raise: Some(seq(&[s("SSWV", "MLKJI", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const ARACHNOTRON: ActorDefinition = ActorDefinition {
    class: ActorClass::Arachnotron,
    editor_number: Some(68),
    health: 500,
    radius: 64,
    height: 64,
    speed: 12,
    mass: 600,
    pain_chance: 128,
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("BSPI"),
        see: Some(seq(
            &[
                s("BSPI", "A", 20, None),
                s("BSPI", "A", 3, a(BabyMetal)),
                s("BSPI", "ABBCC", 3, a(Chase)),
                s("BSPI", "D", 3, a(BabyMetal)),
                s("BSPI", "DEEFF", 3, a(Chase)),
            ],
            goto(StateLabel::See, 1),
        )),
        melee: None,
        missile: Some(seq(
            &[
                lit("BSPI", "A", 20, a(FaceTarget)),
                lit("BSPI", "G", 4, a(BspiAttack)),
                lit("BSPI", "H", 4, None),
                lit("BSPI", "H", 1, a(SpidRefire)),
            ],
            goto(StateLabel::Missile, 1),
        )),
        pain: Some(seq(
            &[s("BSPI", "I", 3, None), s("BSPI", "I", 3, a(Pain))],
            goto(StateLabel::See, 1),
        )),
        death: Some(seq(
            &[
                s("BSPI", "J", 20, a(Scream)),
                s("BSPI", "K", 7, a(Fall)),
                s("BSPI", "LMNO", 7, None),
                s("BSPI", "P", -1, a(BossDeath)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(
            &[s("BSPI", "PONMLKJ", 5, None)],
            goto(StateLabel::See, 1),
        )),
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const ARACHNOTRON_PLASMA: ActorDefinition = ActorDefinition {
    class: ActorClass::ArachnotronPlasma,
    radius: 13,
    speed: 25,
    damage: 5,
    fast_speed: None,
    states: ActorStates {
        spawn: seq(&[lit("APLS", "AB", 5, None)], LOOP),
        death: Some(seq(&[lit("APBX", "ABCDE", 5, None)], STOP)),
        ..DOOM_IMP_BALL.states
    },
    ..DOOM_IMP_BALL
};

pub(super) const FATSO: ActorDefinition = ActorDefinition {
    class: ActorClass::Fatso,
    editor_number: Some(67),
    health: 600,
    radius: 48,
    height: 64,
    mass: 1000,
    pain_chance: 80,
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("FATT", "AB", 15, a(Look))], LOOP),
        see: Some(seq(&[s("FATT", "AABBCCDDEEFF", 4, a(Chase))], LOOP)),
        melee: None,
        missile: Some(seq(
            &[
                s("FATT", "G", 20, a(FatRaise)),
                lit("FATT", "H", 10, a(FatAttack1)),
                s("FATT", "IG", 5, a(FaceTarget)),
                lit("FATT", "H", 10, a(FatAttack2)),
                s("FATT", "IG", 5, a(FaceTarget)),
                lit("FATT", "H", 10, a(FatAttack3)),
                s("FATT", "IG", 5, a(FaceTarget)),
            ],
            SEE,
        )),
        pain: pain!("FATT", "J", 3),
        death: Some(seq(
            &[
                s("FATT", "K", 6, None),
                s("FATT", "L", 6, a(Scream)),
                s("FATT", "M", 6, a(Fall)),
                s("FATT", "NOPQRS", 6, None),
                s("FATT", "T", -1, a(BossDeath)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("FATT", "RQPONMLK", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const FAT_SHOT: ActorDefinition = ActorDefinition {
    class: ActorClass::FatShot,
    speed: 20,
    damage: 8,
    fast_speed: None,
    states: ActorStates {
        spawn: seq(&[lit("MANF", "AB", 4, None)], LOOP),
        death: Some(seq(
            &[
                lit("MISL", "B", 8, None),
                lit("MISL", "C", 6, None),
                lit("MISL", "D", 4, None),
            ],
            STOP,
        )),
        ..DOOM_IMP_BALL.states
    },
    ..DOOM_IMP_BALL
};

pub(super) const PAIN_ELEMENTAL: ActorDefinition = ActorDefinition {
    class: ActorClass::PainElemental,
    editor_number: Some(71),
    health: 400,
    radius: 31,
    mass: 400,
    pain_chance: 128,
    flags: FLYING_MONSTER,
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("PAIN", "A", 10, a(Look))], LOOP),
        see: Some(seq(&[s("PAIN", "AABBCC", 3, a(Chase))], LOOP)),
        melee: None,
        missile: Some(seq(
            &[
                s("PAIN", "DE", 5, a(FaceTarget)),
                lit("PAIN", "F", 5, a(FaceTarget)),
                lit("PAIN", "F", 0, a(PainAttack)),
            ],
            SEE,
        )),
        pain: Some(seq(
            &[s("PAIN", "G", 6, None), s("PAIN", "G", 6, a(Pain))],
            SEE,
        )),
        death: Some(seq(
            &[
                lit("PAIN", "H", 8, None),
                lit("PAIN", "I", 8, a(Scream)),
                lit("PAIN", "JK", 8, None),
                lit("PAIN", "L", 8, a(PainDie)),
                lit("PAIN", "M", 8, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("PAIN", "MLKJIH", 8, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const REVENANT: ActorDefinition = ActorDefinition {
    class: ActorClass::Revenant,
    editor_number: Some(66),
    health: 300,
    speed: 10,
    mass: 500,
    pain_chance: 100,
    melee_threshold: 196,
    flags: ActorFlags { missile_more: true, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("SKEL"),
        see: Some(seq(&[s("SKEL", "AABBCCDDEEFF", 2, a(Chase))], LOOP)),
        melee: Some(seq(
            &[
                s("SKEL", "G", 0, a(FaceTarget)),
                s("SKEL", "G", 6, a(SkelWhoosh)),
                s("SKEL", "H", 6, a(FaceTarget)),
                s("SKEL", "I", 6, a(SkelFist)),
            ],
            SEE,
        )),
        missile: Some(seq(
            &[
                lit("SKEL", "J", 0, a(FaceTarget)),
                lit("SKEL", "J", 10, a(FaceTarget)),
                s("SKEL", "K", 10, a(SkelMissile)),
                s("SKEL", "K", 10, a(FaceTarget)),
            ],
            SEE,
        )),
        pain: pain!("SKEL", "L", 5),
        death: Some(seq(
            &[
                s("SKEL", "LM", 7, None),
                s("SKEL", "N", 7, a(Scream)),
                s("SKEL", "O", 7, a(Fall)),
                s("SKEL", "P", 7, None),
                s("SKEL", "Q", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("SKEL", "QPONML", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const REVENANT_TRACER: ActorDefinition = ActorDefinition {
    class: ActorClass::RevenantTracer,
    radius: 11,
    speed: 10,
    damage: 10,
    fast_speed: None,
    states: ActorStates {
        spawn: seq(&[lit("FATB", "AB", 2, a(Tracer))], LOOP),
        death: Some(seq(
            &[
                lit("FBXP", "A", 8, None),
                lit("FBXP", "B", 6, None),
                lit("FBXP", "C", 4, None),
            ],
            STOP,
        )),
        ..DOOM_IMP_BALL.states
    },
    ..DOOM_IMP_BALL
};

pub(super) const REVENANT_TRACER_SMOKE: ActorDefinition = ActorDefinition {
    class: ActorClass::RevenantTracerSmoke,
    states: ActorStates {
        spawn: seq(&[s("PUFF", "BCBCD", 4, None)], STOP),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};

/// The source's mass of 10,000,000 does not fit; the largest `mass` is as
/// immovable.
pub(super) const COMMANDER_KEEN: ActorDefinition = ActorDefinition {
    class: ActorClass::CommanderKeen,
    editor_number: Some(72),
    health: 100,
    radius: 16,
    height: 72,
    speed: 0,
    mass: u16::MAX,
    pain_chance: 256,
    flags: ActorFlags { no_gravity: true, spawn_ceiling: true, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("KEEN", "A", -1, None)], STOP),
        see: None,
        melee: None,
        missile: None,
        pain: Some(seq(
            &[s("KEEN", "M", 4, None), s("KEEN", "M", 8, a(Pain))],
            goto(StateLabel::Spawn, 0),
        )),
        death: Some(seq(
            &[
                s("KEEN", "AB", 6, None),
                s("KEEN", "C", 6, a(Scream)),
                s("KEEN", "DEFGHIJ", 6, None),
                s("KEEN", "K", 6, a(KeenDie)),
                s("KEEN", "L", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const ARCHVILE: ActorDefinition = ActorDefinition {
    class: ActorClass::Archvile,
    editor_number: Some(64),
    health: 700,
    speed: 15,
    mass: 500,
    pain_chance: 10,
    max_target_range: 896,
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("VILE"),
        see: Some(seq(&[s("VILE", "AABBCCDDEEFF", 2, a(VileChase))], LOOP)),
        melee: None,
        missile: Some(seq(
            &[
                lit("VILE", "G", 0, a(VileStart)),
                lit("VILE", "G", 10, a(FaceTarget)),
                lit("VILE", "H", 8, a(VileTarget)),
                lit("VILE", "IJKLMN", 8, a(FaceTarget)),
                lit("VILE", "O", 8, a(VileAttack)),
                lit("VILE", "P", 20, None),
            ],
            SEE,
        )),
        pain: pain!("VILE", "Q", 5),
        death: Some(seq(
            &[
                s("VILE", "Q", 7, None),
                s("VILE", "R", 7, a(Scream)),
                s("VILE", "S", 7, a(Fall)),
                s("VILE", "TUVW", 7, None),
                s("VILE", "XY", 5, None),
                s("VILE", "Z", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: Some(seq(
            &[
                lit("VILE", "[", 10, None),
                lit("VILE", "\\", 10, None),
                lit("VILE", "]", 10, None),
            ],
            SEE,
        )),
    },
    ..ZOMBIEMAN
};

/// The arch-vile's fire, which burns in front of its victim.
pub(super) const ARCHVILE_FIRE: ActorDefinition = ActorDefinition {
    class: ActorClass::ArchvileFire,
    states: ActorStates {
        spawn: seq(
            &[
                lit("FIRE", "A", 2, a(StartFire)),
                lit("FIRE", "BAB", 2, a(Fire)),
                lit("FIRE", "C", 2, a(FireCrackle)),
                lit("FIRE", "BCBCDCDCDEDED", 2, a(Fire)),
                lit("FIRE", "E", 2, a(FireCrackle)),
                lit("FIRE", "FEFEFGHGHGH", 2, a(Fire)),
            ],
            STOP,
        ),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};

pub(super) const BOSS_BRAIN: ActorDefinition = ActorDefinition {
    class: ActorClass::BossBrain,
    editor_number: Some(88),
    health: 250,
    radius: 16,
    height: 16,
    speed: 0,
    mass: u16::MAX,
    pain_chance: 255,
    reaction_time: 8,
    flags: ActorFlags { count_kill: false, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("BBRN", "A", -1, None)], STOP),
        see: None,
        melee: None,
        missile: None,
        pain: Some(seq(
            &[s("BBRN", "B", 36, a(BrainPain))],
            goto(StateLabel::Spawn, 0),
        )),
        death: Some(seq(
            &[
                s("BBRN", "A", 100, a(BrainScream)),
                s("BBRN", "A", 10, None),
                s("BBRN", "A", 10, None),
                s("BBRN", "A", -1, a(BrainDie)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const BOSS_SPIT: ActorDefinition = ActorDefinition {
    class: ActorClass::BossSpit,
    editor_number: Some(89),
    health: 1000,
    radius: 20,
    height: 32,
    speed: 0,
    mass: 100,
    pain_chance: 0,
    flags: ActorFlags { no_blockmap: true, no_sector: true, ..NO_FLAGS },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("SSWV", "A", 10, a(Look))], LOOP),
        see: Some(seq(
            &[
                s("SSWV", "A", 181, a(BrainAwake)),
                s("SSWV", "A", 150, a(BrainSpit)),
            ],
            goto(StateLabel::See, 1),
        )),
        melee: None,
        missile: None,
        pain: None,
        death: None,
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const BOSS_TARGET: ActorDefinition = ActorDefinition {
    class: ActorClass::BossTarget,
    editor_number: Some(87),
    health: 1000,
    radius: 20,
    height: 32,
    speed: 0,
    mass: 100,
    pain_chance: 0,
    flags: ActorFlags { no_blockmap: true, no_sector: true, ..NO_FLAGS },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("TROO", "A", -1, None)], STOP),
        see: None,
        melee: None,
        missile: None,
        pain: None,
        death: None,
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

pub(super) const SPAWN_SHOT: ActorDefinition = ActorDefinition {
    class: ActorClass::SpawnShot,
    editor_number: None,
    health: 1000,
    radius: 6,
    height: 32,
    speed: 10,
    damage: 3,
    flags: ActorFlags {
        missile: true,
        no_blockmap: true,
        dropoff: true,
        no_gravity: true,
        no_clip: true,
        ..NO_FLAGS
    },
    drop_item: None,
    states: ActorStates {
        spawn: seq(
            &[
                lit("BOSF", "A", 3, a(SpawnSound)),
                lit("BOSF", "B", 3, a(SpawnFly)),
                lit("BOSF", "C", 3, a(SpawnFly)),
                lit("BOSF", "D", 3, a(SpawnFly)),
            ],
            LOOP,
        ),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};

pub(super) const SPAWN_FIRE: ActorDefinition = ActorDefinition {
    class: ActorClass::SpawnFire,
    editor_number: None,
    states: ActorStates {
        spawn: seq(&[lit("FIRE", "ABCDEFGH", 4, a(Fire))], STOP),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};
