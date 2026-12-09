//! The player's weapons.

use super::super::{
    ActionFunction::{FirePistol, Light1, Lower, Raise, ReFire, WeaponReady},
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
