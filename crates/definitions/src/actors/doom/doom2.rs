//! Doom II monsters.

use super::super::ActionFunction::{
    BabyMetal, BossDeath, BruisAttack, BspiAttack, CPosAttack, CPosRefire,
    Chase, FaceTarget, Fall, FatAttack1, FatAttack2, FatAttack3, FatRaise,
    Look, Pain, PainAttack, PainDie, Scream, SpidRefire, XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorStates, BARON_OF_HELL, CLIP,
    DOOM_IMP_BALL, FLYING_MONSTER, LOOP, SEE, STOP, ZOMBIEMAN, a, goto, lit, s,
    seq,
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
                lit("CPOS", "F", 1, a(CPosRefire)),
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
    },
    ..ZOMBIEMAN
};
