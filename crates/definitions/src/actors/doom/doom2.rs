//! Doom II monsters.

use super::super::ActionFunction::{
    BruisAttack, CPosAttack, CPosRefire, Chase, FaceTarget, Fall, Look, Pain,
    Scream, XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorStates, BARON_OF_HELL, CLIP, LOOP, SEE,
    STOP, ZOMBIEMAN, a, goto, lit, s, seq,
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
