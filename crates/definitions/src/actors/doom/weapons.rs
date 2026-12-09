//! The player's weapons.

use super::super::{
    ActionFunction::{
        BfgSound, BfgSpray, CheckReload, CloseShotgun2, FireBfg, FireCGun,
        FireMissile, FirePistol, FirePlasma, FireShotgun, FireShotgun2,
        GunFlash, Light1, Light2, LoadShotgun2, Lower, OpenShotgun2, Punch,
        Raise, ReFire, Saw, WeaponReady,
    },
    AmmoType, WeaponDefinition, WeaponStates,
};
use super::{
    ActorClass, ActorDefinition, ActorStates, BULLET_PUFF, DOOM_IMP_BALL, LOOP,
    NO_FLAGS, STOP, a, goto, lit, s, seq, then,
};
use crate::actors::StateLabel;

pub(super) const PISTOL: ActorDefinition = ActorDefinition {
    class: ActorClass::Pistol,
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
    flags: NO_FLAGS,
    drop_item: None,
    states: ActorStates {
        spawn: seq(&[s("PIST", "A", -1, None)], STOP),
        see: None,
        melee: None,
        missile: None,
        pain: None,
        death: None,
        xdeath: None,
        raise: None,
        heal: None,
    },
    fast_speed: None,
    weapon: Some(WeaponDefinition {
        ammo_type: Some(AmmoType::Bullets),
        ammo_use: 1,
        states: WeaponStates {
            select: seq(&[s("PISG", "A", 1, a(Raise))], LOOP),
            deselect: seq(&[s("PISG", "A", 1, a(Lower))], LOOP),
            ready: seq(&[s("PISG", "A", 1, a(WeaponReady))], LOOP),
            fire: seq(
                &[
                    s("PISG", "A", 4, None),
                    s("PISG", "B", 6, a(FirePistol)),
                    s("PISG", "C", 4, None),
                    s("PISG", "B", 5, a(ReFire)),
                ],
                goto(StateLabel::Ready, 0),
            ),
            flash: Some(seq(&[lit("PISF", "A", 7, a(Light1))], STOP)),
        },
    }),
};

/// A weapon held in view that uses `ammo_use` of `ammo_type` per attack.
const fn weapon(
    class: ActorClass,
    ammo_type: AmmoType,
    ammo_use: u8,
    states: WeaponStates,
) -> ActorDefinition {
    ActorDefinition {
        class,
        weapon: Some(WeaponDefinition {
            ammo_type: Some(ammo_type),
            ammo_use,
            states,
        }),
        ..PISTOL
    }
}

pub(super) const SHOTGUN: ActorDefinition = weapon(
    ActorClass::Shotgun,
    AmmoType::Shells,
    1,
    WeaponStates {
        select: seq(&[s("SHTG", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("SHTG", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("SHTG", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[
                s("SHTG", "A", 3, None),
                s("SHTG", "A", 7, a(FireShotgun)),
                s("SHTG", "BC", 5, None),
                s("SHTG", "D", 4, None),
                s("SHTG", "CB", 5, None),
                s("SHTG", "A", 3, None),
                s("SHTG", "A", 7, a(ReFire)),
            ],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[lit("SHTF", "A", 4, a(Light1)), lit("SHTF", "B", 3, a(Light2))],
            STOP,
        )),
    },
);

/// Each firing frame shows the flash frame of the same index, which ends
/// after its own frame.
pub(super) const CHAINGUN: ActorDefinition = weapon(
    ActorClass::Chaingun,
    AmmoType::Bullets,
    1,
    WeaponStates {
        select: seq(&[s("CHGG", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("CHGG", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("CHGG", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[
                s("CHGG", "A", 4, a(FireCGun)),
                s("CHGG", "B", 4, a(FireCGun)),
                s("CHGG", "B", 0, a(ReFire)),
            ],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[
                then(lit("CHGF", "A", 5, a(Light1)), STOP),
                lit("CHGF", "B", 5, a(Light2)),
            ],
            STOP,
        )),
    },
);

pub(super) const ROCKET_LAUNCHER: ActorDefinition = weapon(
    ActorClass::RocketLauncher,
    AmmoType::Rockets,
    1,
    WeaponStates {
        select: seq(&[s("MISG", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("MISG", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("MISG", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[
                s("MISG", "B", 8, a(GunFlash)),
                s("MISG", "B", 12, a(FireMissile)),
                s("MISG", "B", 0, a(ReFire)),
            ],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[
                lit("MISF", "A", 3, a(Light1)),
                lit("MISF", "B", 4, None),
                lit("MISF", "CD", 4, a(Light2)),
            ],
            STOP,
        )),
    },
);

/// Each shot shows one of the two flash frames at random.
pub(super) const PLASMA_RIFLE: ActorDefinition = weapon(
    ActorClass::PlasmaRifle,
    AmmoType::Cells,
    1,
    WeaponStates {
        select: seq(&[s("PLSG", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("PLSG", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("PLSG", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[s("PLSG", "A", 3, a(FirePlasma)), s("PLSG", "B", 20, a(ReFire))],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[
                then(lit("PLSF", "A", 4, a(Light1)), STOP),
                lit("PLSF", "B", 4, a(Light1)),
            ],
            STOP,
        )),
    },
);

pub(super) const BFG9000: ActorDefinition = weapon(
    ActorClass::Bfg9000,
    AmmoType::Cells,
    40,
    WeaponStates {
        select: seq(&[s("BFGG", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("BFGG", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("BFGG", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[
                s("BFGG", "A", 20, a(BfgSound)),
                s("BFGG", "B", 10, a(GunFlash)),
                s("BFGG", "B", 10, a(FireBfg)),
                s("BFGG", "B", 20, a(ReFire)),
            ],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[lit("BFGF", "A", 11, a(Light1)), lit("BFGF", "B", 6, a(Light2))],
            STOP,
        )),
    },
);

pub(super) const CHAINSAW: ActorDefinition = ActorDefinition {
    class: ActorClass::Chainsaw,
    weapon: Some(WeaponDefinition {
        ammo_type: None,
        ammo_use: 0,
        states: WeaponStates {
            select: seq(&[s("SAWG", "C", 1, a(Raise))], LOOP),
            deselect: seq(&[s("SAWG", "C", 1, a(Lower))], LOOP),
            ready: seq(&[s("SAWG", "CD", 4, a(WeaponReady))], LOOP),
            fire: seq(
                &[s("SAWG", "AB", 4, a(Saw)), s("SAWG", "B", 0, a(ReFire))],
                goto(StateLabel::Ready, 0),
            ),
            flash: None,
        },
    }),
    ..PISTOL
};

pub(super) const FIST: ActorDefinition = ActorDefinition {
    class: ActorClass::Fist,
    weapon: Some(WeaponDefinition {
        ammo_type: None,
        ammo_use: 0,
        states: WeaponStates {
            select: seq(&[s("PUNG", "A", 1, a(Raise))], LOOP),
            deselect: seq(&[s("PUNG", "A", 1, a(Lower))], LOOP),
            ready: seq(&[s("PUNG", "A", 1, a(WeaponReady))], LOOP),
            fire: seq(
                &[
                    s("PUNG", "B", 4, None),
                    s("PUNG", "C", 4, a(Punch)),
                    s("PUNG", "D", 5, None),
                    s("PUNG", "C", 4, None),
                    s("PUNG", "B", 5, a(ReFire)),
                ],
                goto(StateLabel::Ready, 0),
            ),
            flash: None,
        },
    }),
    ..PISTOL
};

/// Closing the barrels fires again while attack is held.
pub(super) const SUPER_SHOTGUN: ActorDefinition = weapon(
    ActorClass::SuperShotgun,
    AmmoType::Shells,
    2,
    WeaponStates {
        select: seq(&[s("SHT2", "A", 1, a(Raise))], LOOP),
        deselect: seq(&[s("SHT2", "A", 1, a(Lower))], LOOP),
        ready: seq(&[s("SHT2", "A", 1, a(WeaponReady))], LOOP),
        fire: seq(
            &[
                s("SHT2", "A", 3, None),
                s("SHT2", "A", 7, a(FireShotgun2)),
                s("SHT2", "B", 7, None),
                s("SHT2", "C", 7, a(CheckReload)),
                s("SHT2", "D", 7, a(OpenShotgun2)),
                s("SHT2", "E", 7, None),
                s("SHT2", "F", 7, a(LoadShotgun2)),
                s("SHT2", "G", 6, None),
                s("SHT2", "H", 6, a(CloseShotgun2)),
                s("SHT2", "A", 5, a(ReFire)),
            ],
            goto(StateLabel::Ready, 0),
        ),
        flash: Some(seq(
            &[lit("SHT2", "I", 5, a(Light1)), lit("SHT2", "J", 4, a(Light2))],
            STOP,
        )),
    },
);

pub(super) const PLASMA_BALL: ActorDefinition = ActorDefinition {
    class: ActorClass::PlasmaBall,
    radius: 13,
    speed: 25,
    damage: 5,
    fast_speed: None,
    states: ActorStates {
        spawn: seq(&[lit("PLSS", "AB", 6, None)], LOOP),
        death: Some(seq(&[lit("PLSE", "ABCDE", 4, None)], STOP)),
        ..DOOM_IMP_BALL.states
    },
    ..DOOM_IMP_BALL
};

pub(super) const BFG_BALL: ActorDefinition = ActorDefinition {
    class: ActorClass::BfgBall,
    damage: 100,
    states: ActorStates {
        spawn: seq(&[lit("BFS1", "AB", 4, None)], LOOP),
        death: Some(seq(
            &[
                lit("BFE1", "AB", 8, None),
                lit("BFE1", "C", 8, a(BfgSpray)),
                lit("BFE1", "DEF", 8, None),
            ],
            STOP,
        )),
        ..DOOM_IMP_BALL.states
    },
    ..PLASMA_BALL
};

/// The burst on each actor a BFG spray hits.
pub(super) const BFG_EXTRA: ActorDefinition = ActorDefinition {
    class: ActorClass::BfgExtra,
    states: ActorStates {
        spawn: seq(&[lit("BFE2", "ABCD", 8, None)], STOP),
        ..BULLET_PUFF.states
    },
    ..BULLET_PUFF
};
