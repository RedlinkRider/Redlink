//! Doom (1993) monsters, their missiles and the player's weapons.
//!
//! Properties and state timings are compatibility facts about classic Doom,
//! written in Redlink's own definitions. They were cross-checked against id
//! Software's released source (linuxdoom-1.10, GPL-2.0) used as a behavior
//! reference; no code or tables were copied.

use super::ActionFunction::{
    self, BossDeath, BrainExplode, Chase, Explode, FaceTarget, Fall, Hoof,
    Look, Metal, Pain, Scream, XScream,
};
use super::{
    ActorClass, ActorDefinition, ActorFlags, ActorStates, FlowControl,
    StateLabel, StateSequence, States,
};

mod weapons;

/// Returns the Doom (1993) actor spawned by map things of `editor_number`.
/// See the [example](crate::actors).
#[must_use]
pub fn doom_actor(editor_number: u16) -> Option<&'static ActorDefinition> {
    ACTORS
        .iter()
        .copied()
        .find(|actor| actor.editor_number == Some(editor_number))
}

pub(super) const fn definition(class: ActorClass) -> &'static ActorDefinition {
    match class {
        ActorClass::ZombieMan => &ZOMBIEMAN,
        ActorClass::ShotgunGuy => &SHOTGUN_GUY,
        ActorClass::DoomImp => &DOOM_IMP,
        ActorClass::Demon => &DEMON,
        ActorClass::Spectre => &SPECTRE,
        ActorClass::Cacodemon => &CACODEMON,
        ActorClass::BaronOfHell => &BARON_OF_HELL,
        ActorClass::LostSoul => &LOST_SOUL,
        ActorClass::SpiderMastermind => &SPIDER_MASTERMIND,
        ActorClass::Cyberdemon => &CYBERDEMON,
        ActorClass::ChaingunGuy => &doom2::CHAINGUN_GUY,
        ActorClass::HellKnight => &doom2::HELL_KNIGHT,
        ActorClass::WolfensteinSS => &doom2::WOLFENSTEIN_SS,
        ActorClass::Arachnotron => &doom2::ARACHNOTRON,
        ActorClass::Fatso => &doom2::FATSO,
        ActorClass::PainElemental => &doom2::PAIN_ELEMENTAL,
        ActorClass::Revenant => &doom2::REVENANT,
        ActorClass::CommanderKeen => &doom2::COMMANDER_KEEN,
        ActorClass::Archvile => &doom2::ARCHVILE,
        ActorClass::DoomImpBall => &DOOM_IMP_BALL,
        ActorClass::CacodemonBall => &CACODEMON_BALL,
        ActorClass::BaronBall => &BARON_BALL,
        ActorClass::Rocket => &ROCKET,
        ActorClass::PlasmaBall => &weapons::PLASMA_BALL,
        ActorClass::BfgBall => &weapons::BFG_BALL,
        ActorClass::BfgExtra => &weapons::BFG_EXTRA,
        ActorClass::ArachnotronPlasma => &doom2::ARACHNOTRON_PLASMA,
        ActorClass::FatShot => &doom2::FAT_SHOT,
        ActorClass::RevenantTracer => &doom2::REVENANT_TRACER,
        ActorClass::RevenantTracerSmoke => &doom2::REVENANT_TRACER_SMOKE,
        ActorClass::ArchvileFire => &doom2::ARCHVILE_FIRE,
        ActorClass::BossBrain => &doom2::BOSS_BRAIN,
        ActorClass::ExplosiveBarrel => &EXPLOSIVE_BARREL,
        ActorClass::BrainExplosion => &BRAIN_EXPLOSION,
        ActorClass::BossSpit => &doom2::BOSS_SPIT,
        ActorClass::BossTarget => &doom2::BOSS_TARGET,
        ActorClass::SpawnShot => &doom2::SPAWN_SHOT,
        ActorClass::SpawnFire => &doom2::SPAWN_FIRE,
        ActorClass::TeleportFog => &TELEPORT_FOG,
        ActorClass::BulletPuff => &BULLET_PUFF,
        ActorClass::Blood => &BLOOD,
        ActorClass::Fist => &weapons::FIST,
        ActorClass::Pistol => &weapons::PISTOL,
        ActorClass::Shotgun => &weapons::SHOTGUN,
        ActorClass::Chaingun => &weapons::CHAINGUN,
        ActorClass::RocketLauncher => &weapons::ROCKET_LAUNCHER,
        ActorClass::PlasmaRifle => &weapons::PLASMA_RIFLE,
        ActorClass::Bfg9000 => &weapons::BFG9000,
        ActorClass::Chainsaw => &weapons::CHAINSAW,
        ActorClass::SuperShotgun => &weapons::SUPER_SHOTGUN,
        ActorClass::DoomPlayer => &DOOM_PLAYER,
    }
}

const ACTORS: &[&ActorDefinition] = &[
    &ZOMBIEMAN,
    &SHOTGUN_GUY,
    &DOOM_IMP,
    &DEMON,
    &SPECTRE,
    &CACODEMON,
    &BARON_OF_HELL,
    &LOST_SOUL,
    &SPIDER_MASTERMIND,
    &CYBERDEMON,
    &doom2::CHAINGUN_GUY,
    &doom2::HELL_KNIGHT,
    &doom2::WOLFENSTEIN_SS,
    &doom2::ARACHNOTRON,
    &doom2::FATSO,
    &doom2::PAIN_ELEMENTAL,
    &doom2::REVENANT,
    &doom2::COMMANDER_KEEN,
    &doom2::ARCHVILE,
    &doom2::BOSS_BRAIN,
    &doom2::BOSS_SPIT,
    &doom2::BOSS_TARGET,
    &EXPLOSIVE_BARREL,
];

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
    missile_more: false,
    spawn_ceiling: false,
    no_sector: false,
    no_clip: false,
    no_blood: false,
};

const MONSTER: ActorFlags =
    ActorFlags { solid: true, shootable: true, count_kill: true, ..NO_FLAGS };

const FLYING_MONSTER: ActorFlags =
    ActorFlags { float: true, no_gravity: true, ..MONSTER };

const MISSILE: ActorFlags = ActorFlags {
    missile: true,
    no_blockmap: true,
    dropoff: true,
    no_gravity: true,
    ..NO_FLAGS
};

const fn a(action: ActionFunction) -> Option<ActionFunction> {
    Some(action)
}

const fn s(
    sprite: &'static str,
    frames: &'static str,
    tics: i16,
    action: Option<ActionFunction>,
) -> States {
    States {
        sprite,
        frames,
        tics,
        bright: false,
        fast: false,
        action,
        flow: None,
    }
}

const fn lit(
    sprite: &'static str,
    frames: &'static str,
    tics: i16,
    action: Option<ActionFunction>,
) -> States {
    States { bright: true, ..s(sprite, frames, tics, action) }
}

/// Marks `states` to last half as long with fast monsters.
const fn fast(states: States) -> States {
    States { fast: true, ..states }
}

/// Ends `states` with `flow` instead of continuing to the next line.
const fn then(states: States, flow: FlowControl) -> States {
    States { flow: Some(flow), ..states }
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

mod doom2;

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
    editor_number: Some(3004),
    health: 20,
    radius: 20,
    height: 56,
    speed: 8,
    mass: 100,
    damage: 0,
    pain_chance: 200,
    reaction_time: 8,
    min_missile_chance: 200,
    melee_threshold: 0,
    max_target_range: 0,
    flags: MONSTER,
    drop_item: Some(CLIP),
    fast_speed: None,
    weapon: None,
    states: ActorStates {
        spawn: spawn!("POSS"),
        see: see!("POSS", 4),
        melee: None,
        missile: Some(seq(
            &[
                s("POSS", "E", 10, a(FaceTarget)),
                s("POSS", "F", 8, a(ActionFunction::PosAttack)),
                s("POSS", "E", 8, None),
            ],
            SEE,
        )),
        pain: pain!("POSS", "G", 3),
        death: zombie_death!("POSS"),
        xdeath: zombie_xdeath!("POSS"),
        raise: Some(seq(&[s("POSS", "KJIH", 5, None)], SEE)),
        heal: None,
    },
};

const SHOTGUN_GUY: ActorDefinition = ActorDefinition {
    class: ActorClass::ShotgunGuy,
    editor_number: Some(9),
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
                lit("SPOS", "F", 10, a(ActionFunction::SPosAttack)),
                s("SPOS", "E", 10, None),
            ],
            SEE,
        )),
        pain: pain!("SPOS", "G", 3),
        death: zombie_death!("SPOS"),
        xdeath: zombie_xdeath!("SPOS"),
        raise: Some(seq(&[s("SPOS", "LKJIH", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

const DOOM_IMP_ATTACK: StateSequence = seq(
    &[
        s("TROO", "EF", 8, a(FaceTarget)),
        s("TROO", "G", 6, a(ActionFunction::TroopAttack)),
    ],
    SEE,
);

const DOOM_IMP: ActorDefinition = ActorDefinition {
    class: ActorClass::DoomImp,
    editor_number: Some(3001),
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
        raise: Some(seq(
            &[s("TROO", "ML", 8, None), s("TROO", "KJI", 6, None)],
            SEE,
        )),
        heal: None,
    },
    ..ZOMBIEMAN
};

const DEMON: ActorDefinition = ActorDefinition {
    class: ActorClass::Demon,
    editor_number: Some(3002),
    health: 150,
    radius: 30,
    speed: 10,
    mass: 400,
    pain_chance: 180,
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("SARG"),
        see: Some(seq(&[fast(s("SARG", "AABBCCDD", 2, a(Chase)))], LOOP)),
        melee: Some(seq(
            &[
                fast(s("SARG", "EF", 8, a(FaceTarget))),
                fast(s("SARG", "G", 8, a(ActionFunction::SargAttack))),
            ],
            SEE,
        )),
        missile: None,
        pain: Some(seq(
            &[fast(s("SARG", "H", 2, None)), fast(s("SARG", "H", 2, a(Pain)))],
            SEE,
        )),
        death: Some(seq(
            &[
                s("SARG", "I", 8, None),
                s("SARG", "J", 8, a(Scream)),
                s("SARG", "K", 4, None),
                s("SARG", "L", 4, a(Fall)),
                s("SARG", "M", 4, None),
                s("SARG", "N", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("SARG", "NMLKJI", 5, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

const SPECTRE: ActorDefinition = ActorDefinition {
    class: ActorClass::Spectre,
    editor_number: Some(58),
    flags: ActorFlags { shadow: true, ..MONSTER },
    ..DEMON
};

const CACODEMON_ATTACK: StateSequence = seq(
    &[
        s("HEAD", "BC", 5, a(FaceTarget)),
        lit("HEAD", "D", 5, a(ActionFunction::HeadAttack)),
    ],
    SEE,
);

const CACODEMON: ActorDefinition = ActorDefinition {
    class: ActorClass::Cacodemon,
    editor_number: Some(3005),
    health: 400,
    radius: 31,
    mass: 400,
    pain_chance: 128,
    flags: FLYING_MONSTER,
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("HEAD", "A", 10, a(Look))], LOOP),
        see: Some(seq(&[s("HEAD", "A", 3, a(Chase))], LOOP)),
        melee: None,
        missile: Some(CACODEMON_ATTACK),
        pain: Some(seq(
            &[
                s("HEAD", "E", 3, None),
                s("HEAD", "E", 3, a(Pain)),
                s("HEAD", "F", 6, None),
            ],
            SEE,
        )),
        death: Some(seq(
            &[
                s("HEAD", "G", 8, None),
                s("HEAD", "H", 8, a(Scream)),
                s("HEAD", "IJ", 8, None),
                s("HEAD", "K", 8, a(Fall)),
                s("HEAD", "L", -1, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("HEAD", "LKJIHG", 8, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

const BARON_ATTACK: StateSequence = seq(
    &[
        s("BOSS", "EF", 8, a(FaceTarget)),
        s("BOSS", "G", 8, a(ActionFunction::BruisAttack)),
    ],
    SEE,
);

const BARON_OF_HELL: ActorDefinition = ActorDefinition {
    class: ActorClass::BaronOfHell,
    editor_number: Some(3003),
    health: 1000,
    radius: 24,
    height: 64,
    mass: 1000,
    pain_chance: 50,
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("BOSS"),
        see: see!("BOSS", 3),
        melee: Some(BARON_ATTACK),
        missile: Some(BARON_ATTACK),
        pain: pain!("BOSS", "H", 2),
        death: Some(seq(
            &[
                s("BOSS", "I", 8, None),
                s("BOSS", "J", 8, a(Scream)),
                s("BOSS", "K", 8, None),
                s("BOSS", "L", 8, a(Fall)),
                s("BOSS", "MN", 8, None),
                s("BOSS", "O", -1, a(BossDeath)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: Some(seq(&[s("BOSS", "ONMLKJI", 8, None)], SEE)),
        heal: None,
    },
    ..ZOMBIEMAN
};

const LOST_SOUL: ActorDefinition = ActorDefinition {
    class: ActorClass::LostSoul,
    editor_number: Some(3006),
    health: 100,
    radius: 16,
    mass: 50,
    damage: 3,
    pain_chance: 256,
    flags: ActorFlags {
        count_kill: false,
        missile_more: true,
        ..FLYING_MONSTER
    },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[lit("SKUL", "AB", 10, a(Look))], LOOP),
        see: Some(seq(&[lit("SKUL", "AB", 6, a(Chase))], LOOP)),
        melee: None,
        missile: Some(seq(
            &[
                lit("SKUL", "C", 10, a(FaceTarget)),
                lit("SKUL", "D", 4, a(ActionFunction::SkullAttack)),
                lit("SKUL", "CD", 4, None),
            ],
            goto(StateLabel::Missile, 2),
        )),
        pain: Some(seq(
            &[lit("SKUL", "E", 3, None), lit("SKUL", "E", 3, a(Pain))],
            SEE,
        )),
        death: Some(seq(
            &[
                lit("SKUL", "F", 6, None),
                lit("SKUL", "G", 6, a(Scream)),
                lit("SKUL", "H", 6, None),
                lit("SKUL", "I", 6, a(Fall)),
                s("SKUL", "JK", 6, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

const SPIDER_MASTERMIND: ActorDefinition = ActorDefinition {
    class: ActorClass::SpiderMastermind,
    editor_number: Some(7),
    health: 3000,
    radius: 128,
    height: 100,
    speed: 12,
    mass: 1000,
    pain_chance: 40,
    flags: ActorFlags { missile_more: true, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("SPID"),
        see: Some(seq(
            &[
                s("SPID", "A", 3, a(Metal)),
                s("SPID", "ABB", 3, a(Chase)),
                s("SPID", "C", 3, a(Metal)),
                s("SPID", "CDD", 3, a(Chase)),
                s("SPID", "E", 3, a(Metal)),
                s("SPID", "EFF", 3, a(Chase)),
            ],
            LOOP,
        )),
        melee: None,
        missile: Some(seq(
            &[
                lit("SPID", "A", 20, a(FaceTarget)),
                lit("SPID", "GH", 4, a(ActionFunction::SPosAttack)),
                lit("SPID", "H", 1, a(ActionFunction::SpidRefire)),
            ],
            goto(StateLabel::Missile, 1),
        )),
        pain: pain!("SPID", "I", 3),
        death: Some(seq(
            &[
                s("SPID", "J", 20, a(Scream)),
                s("SPID", "K", 10, a(Fall)),
                s("SPID", "LMNOPQR", 10, None),
                s("SPID", "S", 30, None),
                s("SPID", "S", -1, a(BossDeath)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

const CYBERDEMON: ActorDefinition = ActorDefinition {
    class: ActorClass::Cyberdemon,
    editor_number: Some(16),
    health: 4000,
    radius: 40,
    height: 110,
    speed: 16,
    mass: 1000,
    pain_chance: 20,
    min_missile_chance: 160,
    flags: ActorFlags { missile_more: true, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: spawn!("CYBR"),
        see: Some(seq(
            &[
                s("CYBR", "A", 3, a(Hoof)),
                s("CYBR", "ABBCC", 3, a(Chase)),
                s("CYBR", "D", 3, a(Metal)),
                s("CYBR", "D", 3, a(Chase)),
            ],
            LOOP,
        )),
        melee: None,
        missile: Some(seq(
            &[
                s("CYBR", "E", 6, a(FaceTarget)),
                s("CYBR", "F", 12, a(ActionFunction::CyberAttack)),
                s("CYBR", "E", 12, a(FaceTarget)),
                s("CYBR", "F", 12, a(ActionFunction::CyberAttack)),
                s("CYBR", "E", 12, a(FaceTarget)),
                s("CYBR", "F", 12, a(ActionFunction::CyberAttack)),
            ],
            SEE,
        )),
        pain: Some(seq(&[s("CYBR", "G", 10, a(Pain))], SEE)),
        death: Some(seq(
            &[
                s("CYBR", "H", 10, None),
                s("CYBR", "I", 10, a(Scream)),
                s("CYBR", "JKL", 10, None),
                s("CYBR", "M", 10, a(Fall)),
                s("CYBR", "NO", 10, None),
                s("CYBR", "P", 30, None),
                s("CYBR", "P", -1, a(BossDeath)),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

macro_rules! ball {
    ($class:ident, $sprite:literal, $speed:literal, $damage:literal) => {
        ActorDefinition {
            class: ActorClass::$class,
            editor_number: None,
            health: 1000,
            radius: 6,
            height: 8,
            speed: $speed,
            mass: 100,
            damage: $damage,
            pain_chance: 0,
            reaction_time: 8,
            min_missile_chance: 200,
            melee_threshold: 0,
            max_target_range: 0,
            flags: MISSILE,
            drop_item: None,
            fast_speed: Some(20),
            weapon: None,
            states: ActorStates {
                spawn: seq(&[lit($sprite, "AB", 4, None)], LOOP),
                see: None,
                melee: None,
                missile: None,
                pain: None,
                death: Some(seq(&[lit($sprite, "CDE", 6, None)], STOP)),
                xdeath: None,
                raise: None,
                heal: None,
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
    fast_speed: None,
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

/// The boss brain's explosions, which fall as they burst. Source:
/// `MT_ROCKET` in its `S_BRAINEXPLODE` states.
const BRAIN_EXPLOSION: ActorDefinition = ActorDefinition {
    class: ActorClass::BrainExplosion,
    editor_number: None,
    radius: 11,
    height: 8,
    flags: ActorFlags { no_blockmap: true, ..NO_FLAGS },
    states: ActorStates {
        spawn: seq(
            &[
                lit("MISL", "B", 10, None),
                lit("MISL", "C", 10, None),
                lit("MISL", "D", 10, a(BrainExplode)),
            ],
            STOP,
        ),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};

/// Source: `MT_BARREL`.
const EXPLOSIVE_BARREL: ActorDefinition = ActorDefinition {
    class: ActorClass::ExplosiveBarrel,
    editor_number: Some(2035),
    health: 20,
    radius: 10,
    height: 42,
    speed: 0,
    pain_chance: 0,
    flags: ActorFlags {
        solid: true,
        shootable: true,
        no_blood: true,
        ..NO_FLAGS
    },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("BAR1", "AB", 6, None)], LOOP),
        see: None,
        melee: None,
        missile: None,
        pain: None,
        death: Some(seq(
            &[
                lit("BEXP", "A", 5, None),
                lit("BEXP", "B", 5, a(Scream)),
                lit("BEXP", "C", 5, None),
                lit("BEXP", "D", 10, a(Explode)),
                lit("BEXP", "E", 10, None),
            ],
            STOP,
        )),
        xdeath: None,
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

/// The pool of remains a crushed corpse becomes. Source: `S_GIBS`.
pub(super) const GIBS: StateSequence = seq(&[s("POL5", "A", -1, None)], STOP);

/// The flash where something teleports or a monster rises again on
/// Nightmare. Source: `MT_TFOG`.
const TELEPORT_FOG: ActorDefinition = ActorDefinition {
    class: ActorClass::TeleportFog,
    states: ActorStates {
        spawn: seq(&[lit("TFOG", "ABABCDEFGHIJ", 6, None)], STOP),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};

const DOOM_PLAYER: ActorDefinition = ActorDefinition {
    class: ActorClass::DoomPlayer,
    editor_number: None,
    health: 100,
    radius: 16,
    height: 56,
    speed: 0,
    pain_chance: 255,
    reaction_time: 0,
    flags: ActorFlags { count_kill: false, dropoff: true, ..MONSTER },
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("PLAY", "A", -1, None)], STOP),
        see: Some(seq(&[s("PLAY", "ABCD", 4, None)], LOOP)),
        melee: None,
        missile: Some(seq(
            &[s("PLAY", "E", 12, None), lit("PLAY", "F", 6, None)],
            goto(StateLabel::Spawn, 0),
        )),
        pain: Some(seq(
            &[s("PLAY", "G", 4, None), s("PLAY", "G", 4, a(Pain))],
            goto(StateLabel::Spawn, 0),
        )),
        death: Some(seq(
            &[
                s("PLAY", "H", 10, None),
                s("PLAY", "I", 10, a(ActionFunction::PlayerScream)),
                s("PLAY", "J", 10, a(Fall)),
                s("PLAY", "KLM", 10, None),
                s("PLAY", "N", -1, None),
            ],
            STOP,
        )),
        xdeath: Some(seq(
            &[
                s("PLAY", "O", 5, None),
                s("PLAY", "P", 5, a(XScream)),
                s("PLAY", "Q", 5, a(Fall)),
                s("PLAY", "RSTUV", 5, None),
                s("PLAY", "W", -1, None),
            ],
            STOP,
        )),
        raise: None,
        heal: None,
    },
    ..ZOMBIEMAN
};

/// Where a hitscan hits a wall or a bloodless actor. Melee attacks start at
/// frame `C`.
const BULLET_PUFF: ActorDefinition = ActorDefinition {
    class: ActorClass::BulletPuff,
    editor_number: None,
    health: 1000,
    radius: 20,
    height: 16,
    speed: 0,
    mass: 100,
    damage: 0,
    pain_chance: 0,
    reaction_time: 8,
    min_missile_chance: 200,
    melee_threshold: 0,
    max_target_range: 0,
    flags: ActorFlags { no_blockmap: true, no_gravity: true, ..NO_FLAGS },
    drop_item: None,
    fast_speed: None,
    weapon: None,
    states: ActorStates {
        spawn: seq(
            &[lit("PUFF", "A", 4, None), s("PUFF", "BCD", 4, None)],
            STOP,
        ),
        see: None,
        melee: None,
        missile: None,
        pain: None,
        death: None,
        xdeath: None,
        raise: None,
        heal: None,
    },
};

/// Where a hitscan hits a bleeding actor. Smaller hits start at frame `B`
/// or `A`.
const BLOOD: ActorDefinition = ActorDefinition {
    class: ActorClass::Blood,
    flags: ActorFlags { no_blockmap: true, ..NO_FLAGS },
    states: ActorStates {
        spawn: seq(&[s("BLUD", "CBA", 8, None)], STOP),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};
