//! Doom (1993) monsters and their projectiles.
//!
//! Attributes, frame timings and attack damage are compatibility facts about
//! classic Doom, written in Redlink's own model. They were cross-checked
//! against id Software's released source (linuxdoom-1.10, GPL-2.0) used as a
//! behavior reference; no code or tables were copied.

use super::ActorAction::{
    self, Chase, FaceTarget, Fall, GibScream, Look, Pain, Scream,
};
use super::{
    ActorDefinition, ActorSequences, DamageRoll, FrameStrip,
    ProjectileDefinition, ProjectileKind, Sequence, SequenceEnd,
};

/// Returns the Doom (1993) actor spawned by `editor_number`.
#[must_use]
pub fn doom_actor(editor_number: u16) -> Option<&'static ActorDefinition> {
    ACTORS.iter().find(|actor| actor.editor_number == editor_number)
}

pub(super) const fn projectile(
    kind: ProjectileKind,
) -> &'static ProjectileDefinition {
    match kind {
        ProjectileKind::ImpFireball => &IMP_FIREBALL,
        ProjectileKind::CacodemonBall => &CACODEMON_BALL,
        ProjectileKind::BaronBall => &BARON_BALL,
        ProjectileKind::Rocket => &ROCKET,
    }
}

const CLIP: u16 = 2007;
const SHOTGUN: u16 = 2001;

const fn roll(sides: u8, multiplier: u8) -> DamageRoll {
    DamageRoll { sides, multiplier }
}

const fn act(action: ActorAction) -> Option<ActorAction> {
    Some(action)
}

const fn s(
    sprite: &'static str,
    frames: &'static str,
    tics: u16,
    action: Option<ActorAction>,
) -> FrameStrip {
    FrameStrip { sprite, frames, tics, bright: false, action }
}

const fn lit(
    sprite: &'static str,
    frames: &'static str,
    tics: u16,
    action: Option<ActorAction>,
) -> FrameStrip {
    FrameStrip { sprite, frames, tics, bright: true, action }
}

/// A final frame held by [`SequenceEnd::Hold`].
const fn rest(
    sprite: &'static str,
    frame: &'static str,
    action: Option<ActorAction>,
) -> FrameStrip {
    s(sprite, frame, 0, action)
}

const fn seq(strips: &'static [FrameStrip], end: SequenceEnd) -> Sequence {
    Sequence { strips, end }
}

macro_rules! idle {
    ($sprite:literal) => {
        seq(&[s($sprite, "AB", 10, act(Look))], SequenceEnd::Loop(0))
    };
}

macro_rules! walk {
    ($sprite:literal, $tics:literal) => {
        seq(&[s($sprite, "AABBCCDD", $tics, act(Chase))], SequenceEnd::Loop(0))
    };
}

macro_rules! flinch {
    ($sprite:literal, $frame:literal, $tics:literal) => {
        seq(
            &[
                s($sprite, $frame, $tics, None),
                s($sprite, $frame, $tics, act(Pain)),
            ],
            SequenceEnd::Chase,
        )
    };
}

macro_rules! human_death {
    ($sprite:literal) => {
        seq(
            &[
                s($sprite, "H", 5, None),
                s($sprite, "I", 5, act(Scream)),
                s($sprite, "J", 5, act(Fall)),
                s($sprite, "K", 5, None),
                rest($sprite, "L", None),
            ],
            SequenceEnd::Hold,
        )
    };
}

macro_rules! human_gib {
    ($sprite:literal) => {
        seq(
            &[
                s($sprite, "M", 5, None),
                s($sprite, "N", 5, act(GibScream)),
                s($sprite, "O", 5, act(Fall)),
                s($sprite, "PQRST", 5, None),
                rest($sprite, "U", None),
            ],
            SequenceEnd::Hold,
        )
    };
}

const ZOMBIE_BULLET: DamageRoll = roll(5, 3);

const ZOMBIEMAN: ActorDefinition = ActorDefinition {
    editor_number: 3004,
    health: 20,
    radius: 20,
    height: 56,
    speed: 8,
    mass: 100,
    pain_chance: 200,
    reaction_tics: 8,
    counts_as_kill: true,
    flies: false,
    fuzzy: false,
    drops: Some(CLIP),
    sequences: ActorSequences {
        idle: idle!("POSS"),
        chase: walk!("POSS", 4),
        melee: None,
        ranged: Some(seq(
            &[
                s("POSS", "E", 10, act(FaceTarget)),
                s(
                    "POSS",
                    "F",
                    8,
                    act(ActorAction::Hitscan {
                        pellets: 1,
                        damage: ZOMBIE_BULLET,
                    }),
                ),
                s("POSS", "E", 8, None),
            ],
            SequenceEnd::Chase,
        )),
        pain: Some(flinch!("POSS", "G", 3)),
        death: human_death!("POSS"),
        gib: Some(human_gib!("POSS")),
    },
};

const SHOTGUN_GUY: ActorDefinition = ActorDefinition {
    editor_number: 9,
    health: 30,
    pain_chance: 170,
    drops: Some(SHOTGUN),
    sequences: ActorSequences {
        idle: idle!("SPOS"),
        chase: walk!("SPOS", 3),
        melee: None,
        ranged: Some(seq(
            &[
                s("SPOS", "E", 10, act(FaceTarget)),
                lit(
                    "SPOS",
                    "F",
                    10,
                    act(ActorAction::Hitscan {
                        pellets: 3,
                        damage: ZOMBIE_BULLET,
                    }),
                ),
                s("SPOS", "E", 10, None),
            ],
            SequenceEnd::Chase,
        )),
        pain: Some(flinch!("SPOS", "G", 3)),
        death: human_death!("SPOS"),
        gib: Some(human_gib!("SPOS")),
    },
    ..ZOMBIEMAN
};

const IMP_ATTACK: Sequence = seq(
    &[
        s("TROO", "EF", 8, act(FaceTarget)),
        s(
            "TROO",
            "G",
            6,
            act(ActorAction::MeleeOrMissile {
                melee: roll(8, 3),
                missile: ProjectileKind::ImpFireball,
            }),
        ),
    ],
    SequenceEnd::Chase,
);

const IMP: ActorDefinition = ActorDefinition {
    editor_number: 3001,
    health: 60,
    drops: None,
    sequences: ActorSequences {
        idle: idle!("TROO"),
        chase: walk!("TROO", 3),
        melee: Some(IMP_ATTACK),
        ranged: Some(IMP_ATTACK),
        pain: Some(flinch!("TROO", "H", 2)),
        death: seq(
            &[
                s("TROO", "I", 8, None),
                s("TROO", "J", 8, act(Scream)),
                s("TROO", "K", 6, None),
                s("TROO", "L", 6, act(Fall)),
                rest("TROO", "M", None),
            ],
            SequenceEnd::Hold,
        ),
        gib: Some(seq(
            &[
                s("TROO", "N", 5, None),
                s("TROO", "O", 5, act(GibScream)),
                s("TROO", "P", 5, None),
                s("TROO", "Q", 5, act(Fall)),
                s("TROO", "RST", 5, None),
                rest("TROO", "U", None),
            ],
            SequenceEnd::Hold,
        )),
    },
    ..ZOMBIEMAN
};

const ACTORS: &[ActorDefinition] = &[ZOMBIEMAN, SHOTGUN_GUY, IMP];

macro_rules! ball {
    ($sprite:literal, $speed:literal, $damage:literal) => {
        ProjectileDefinition {
            radius: 6,
            height: 8,
            speed: $speed,
            damage: roll(8, $damage),
            splash: None,
            flight: seq(&[lit($sprite, "AB", 4, None)], SequenceEnd::Loop(0)),
            burst: seq(&[lit($sprite, "CDE", 6, None)], SequenceEnd::Vanish),
        }
    };
}

const IMP_FIREBALL: ProjectileDefinition = ball!("BAL1", 10, 3);
const CACODEMON_BALL: ProjectileDefinition = ball!("BAL2", 10, 5);
const BARON_BALL: ProjectileDefinition = ball!("BAL7", 15, 8);

const ROCKET: ProjectileDefinition = ProjectileDefinition {
    radius: 11,
    height: 8,
    speed: 20,
    damage: roll(8, 20),
    splash: Some(128),
    flight: seq(&[lit("MISL", "A", 1, None)], SequenceEnd::Loop(0)),
    burst: seq(
        &[
            lit("MISL", "B", 8, None),
            lit("MISL", "C", 6, None),
            lit("MISL", "D", 4, None),
        ],
        SequenceEnd::Vanish,
    ),
};
