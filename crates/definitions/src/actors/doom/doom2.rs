//! Doom II monsters.

use super::super::ActionFunction::{
    CPosAttack, CPosRefire, Chase, FaceTarget, Fall, Look, Pain, Scream,
    XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorStates, LOOP, SEE, STOP, ZOMBIEMAN, a,
    goto, lit, s, seq,
};
use crate::actors::StateLabel;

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
