//! Doom (1993) monsters and their missiles.
//!
//! Properties and state timings are compatibility facts about classic Doom,
//! written in Redlink's own definitions. They were cross-checked against id
//! Software's released source (linuxdoom-1.10, GPL-2.0) used as a behavior
//! reference; no code or tables were copied.

use super::CodePointer::{
    self, Chase, Explode, FaceTarget, Fall, Look, Pain, Scream, XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorFlags, ActorStates, FlowControl,
    StateLabel, StateSequence, States,
};

/// Returns the Doom (1993) actor spawned by map things of `doomednum`.
#[must_use]
pub fn doom_actor(doomednum: u16) -> Option<&'static ActorDefinition> {
    ACTORS.iter().copied().find(|actor| actor.doomednum == Some(doomednum))
}

pub(super) const fn definition(class: ActorClass) -> &'static ActorDefinition {
    match class {
        ActorClass::ZombieMan => &ZOMBIEMAN,
        ActorClass::ShotgunGuy => &SHOTGUN_GUY,
        ActorClass::DoomImp => &DOOM_IMP,
        ActorClass::DoomImpBall => &DOOM_IMP_BALL,
        ActorClass::CacodemonBall => &CACODEMON_BALL,
        ActorClass::BaronBall => &BARON_BALL,
        ActorClass::Rocket => &ROCKET,
    }
}

const ACTORS: &[&ActorDefinition] = &[&ZOMBIEMAN, &SHOTGUN_GUY, &DOOM_IMP];

const CLIP: u16 = 2007;
const SHOTGUN: u16 = 2001;

const NO_FLAGS: ActorFlags = ActorFlags {
    solid: false,
    shootable: false,
    count_kill: false,
    float: false,
    no_gravity: false,
    shadow: false,
    missile: false,
    no_blockmap: false,
    dropoff: false,
};

const MONSTER: ActorFlags =
    ActorFlags { solid: true, shootable: true, count_kill: true, ..NO_FLAGS };

const MISSILE: ActorFlags = ActorFlags {
    missile: true,
    no_blockmap: true,
    dropoff: true,
    no_gravity: true,
    ..NO_FLAGS
};

const fn a(action: CodePointer) -> Option<CodePointer> {
    Some(action)
}

const fn s(
    sprite: &'static str,
    frames: &'static str,
    tics: i16,
    action: Option<CodePointer>,
) -> States {
    States { sprite, frames, tics, bright: false, action }
}

const fn lit(
    sprite: &'static str,
    frames: &'static str,
    tics: i16,
    action: Option<CodePointer>,
) -> States {
    States { sprite, frames, tics, bright: true, action }
}

const fn seq(states: &'static [States], flow: FlowControl) -> StateSequence {
    StateSequence { states, flow }
}

const fn goto(label: StateLabel, offset: u8) -> FlowControl {
    FlowControl::Goto { label, offset }
}

const SEE: FlowControl = goto(StateLabel::See, 0);
const LOOP: FlowControl = FlowControl::Loop;
const STOP: FlowControl = FlowControl::Stop;

macro_rules! spawn {
    ($sprite:literal) => {
        seq(&[s($sprite, "AB", 10, a(Look))], LOOP)
    };
}

macro_rules! see {
    ($sprite:literal, $tics:literal) => {
        Some(seq(&[s($sprite, "AABBCCDD", $tics, a(Chase))], LOOP))
    };
}

macro_rules! pain {
    ($sprite:literal, $frame:literal, $tics:literal) => {
        Some(seq(
            &[
                s($sprite, $frame, $tics, None),
                s($sprite, $frame, $tics, a(Pain)),
            ],
            SEE,
        ))
    };
}

macro_rules! zombie_death {
    ($sprite:literal) => {
        Some(seq(
            &[
                s($sprite, "H", 5, None),
                s($sprite, "I", 5, a(Scream)),
                s($sprite, "J", 5, a(Fall)),
                s($sprite, "K", 5, None),
                s($sprite, "L", -1, None),
            ],
            STOP,
        ))
    };
}

macro_rules! zombie_xdeath {
    ($sprite:literal) => {
        Some(seq(
            &[
                s($sprite, "M", 5, None),
                s($sprite, "N", 5, a(XScream)),
                s($sprite, "O", 5, a(Fall)),
                s($sprite, "PQRST", 5, None),
                s($sprite, "U", -1, None),
            ],
            STOP,
        ))
    };
}

const ZOMBIEMAN: ActorDefinition = ActorDefinition {
    class: ActorClass::ZombieMan,
    doomednum: Some(3004),
    health: 20,
    radius: 20,
    height: 56,
    speed: 8,
    mass: 100,
    damage: 0,
    pain_chance: 200,
    reaction_time: 8,
    flags: MONSTER,
    drop_item: Some(CLIP),
    states: ActorStates {
        spawn: spawn!("POSS"),
        see: see!("POSS", 4),
        melee: None,
        missile: Some(seq(
            &[
                s("POSS", "E", 10, a(FaceTarget)),
                s("POSS", "F", 8, a(CodePointer::PosAttack)),
                s("POSS", "E", 8, None),
            ],
            SEE,
        )),
        pain: pain!("POSS", "G", 3),
        death: zombie_death!("POSS"),
        xdeath: zombie_xdeath!("POSS"),
    },
};

const SHOTGUN_GUY: ActorDefinition = ActorDefinition {
    class: ActorClass::ShotgunGuy,
    doomednum: Some(9),
    health: 30,
    pain_chance: 170,
    drop_item: Some(SHOTGUN),
    states: ActorStates {
        spawn: spawn!("SPOS"),
        see: see!("SPOS", 3),
        melee: None,
        missile: Some(seq(
            &[
                s("SPOS", "E", 10, a(FaceTarget)),
                lit("SPOS", "F", 10, a(CodePointer::SPosAttack)),
                s("SPOS", "E", 10, None),
            ],
            SEE,
        )),
        pain: pain!("SPOS", "G", 3),
        death: zombie_death!("SPOS"),
        xdeath: zombie_xdeath!("SPOS"),
    },
    ..ZOMBIEMAN
};

const DOOM_IMP_ATTACK: StateSequence = seq(
    &[
        s("TROO", "EF", 8, a(FaceTarget)),
        s("TROO", "G", 6, a(CodePointer::TroopAttack)),
    ],
    SEE,
);

const DOOM_IMP: ActorDefinition = ActorDefinition {
    class: ActorClass::DoomImp,
    doomednum: Some(3001),
    health: 60,
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("TROO"),
        see: see!("TROO", 3),
        melee: Some(DOOM_IMP_ATTACK),
        missile: Some(DOOM_IMP_ATTACK),
        pain: pain!("TROO", "H", 2),
        death: Some(seq(
            &[
                s("TROO", "I", 8, None),
                s("TROO", "J", 8, a(Scream)),
                s("TROO", "K", 6, None),
                s("TROO", "L", 6, a(Fall)),
                s("TROO", "M", -1, None),
            ],
            STOP,
        )),
        xdeath: Some(seq(
            &[
                s("TROO", "N", 5, None),
                s("TROO", "O", 5, a(XScream)),
                s("TROO", "P", 5, None),
                s("TROO", "Q", 5, a(Fall)),
                s("TROO", "RST", 5, None),
                s("TROO", "U", -1, None),
            ],
            STOP,
        )),
    },
    ..ZOMBIEMAN
};

macro_rules! ball {
    ($class:ident, $sprite:literal, $speed:literal, $damage:literal) => {
        ActorDefinition {
            class: ActorClass::$class,
            doomednum: None,
            health: 1000,
            radius: 6,
            height: 8,
            speed: $speed,
            mass: 100,
            damage: $damage,
            pain_chance: 0,
            reaction_time: 8,
            flags: MISSILE,
            drop_item: None,
            states: ActorStates {
                spawn: seq(&[lit($sprite, "AB", 4, None)], LOOP),
                see: None,
                melee: None,
                missile: None,
                pain: None,
                death: Some(seq(&[lit($sprite, "CDE", 6, None)], STOP)),
                xdeath: None,
            },
        }
    };
}

const DOOM_IMP_BALL: ActorDefinition = ball!(DoomImpBall, "BAL1", 10, 3);
const CACODEMON_BALL: ActorDefinition = ball!(CacodemonBall, "BAL2", 10, 5);
const BARON_BALL: ActorDefinition = ball!(BaronBall, "BAL7", 15, 8);

const ROCKET: ActorDefinition = ActorDefinition {
    class: ActorClass::Rocket,
    radius: 11,
    speed: 20,
    damage: 20,
    states: ActorStates {
        spawn: seq(&[lit("MISL", "A", 1, None)], LOOP),
        death: Some(seq(
            &[
                lit("MISL", "B", 8, a(Explode)),
                lit("MISL", "C", 6, None),
                lit("MISL", "D", 4, None),
            ],
            STOP,
        )),
        ..DOOM_IMP_BALL.states
    },
    ..DOOM_IMP_BALL
};
