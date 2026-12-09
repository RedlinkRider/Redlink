//! The player's weapons.

use super::super::{
    ActionFunction::{
        FireCGun, FirePistol, FireShotgun, Light1, Light2, Lower, Raise,
        ReFire, WeaponReady,
    },
    AmmoType, WeaponDefinition, WeaponStates,
};
use super::{
    ActorClass, ActorDefinition, ActorStates, LOOP, NO_FLAGS, STOP, a, goto,
    lit, s, seq,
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

/// A weapon held in view that uses one `ammo_type` per attack.
const fn weapon(
    class: ActorClass,
    ammo_type: AmmoType,
    states: WeaponStates,
) -> ActorDefinition {
    ActorDefinition {
        class,
        weapon: Some(WeaponDefinition {
            ammo_type: Some(ammo_type),
            ammo_use: 1,
            states,
        }),
        ..PISTOL
    }
}

pub(super) const SHOTGUN: ActorDefinition = weapon(
    ActorClass::Shotgun,
    AmmoType::Shells,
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

/// Each firing frame shows the flash frame of the same index.
pub(super) const CHAINGUN: ActorDefinition = weapon(
    ActorClass::Chaingun,
    AmmoType::Bullets,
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
            &[lit("CHGF", "A", 5, a(Light1)), lit("CHGF", "B", 5, a(Light2))],
            STOP,
        )),
    },
);
