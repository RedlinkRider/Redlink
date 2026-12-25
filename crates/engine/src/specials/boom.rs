//! Boom generalized line and sector specials.
//!
//! Bit layouts and parameters follow Boom's generalized-special definitions
//! as published in the prboom-plus sources (`p_spec.h`, `p_genlin.c`,
//! GPL-2.0-or-later). Only the documented facts are used.

use super::{
    Activation, ActiveDoorUse, CeilingAction, CeilingMove, CeilingTarget,
    CrusherAction, CrusherSound, DoorAction, DoorKind, FloorAction,
    FloorTarget, KeyColor, KeyItem, KeyLock, LiftAction, LiftTarget,
    LineAction, LineSpecial, PlaneDirection, PlatformAction, SectorDamage,
    SectorSpecial, SectorTarget, SpecialChange, StairAction, SuitProtection,
    SurfaceChange, SurfaceModel, Trigger,
};
use crate::clock::tics;

const CRUSHER_BASE: i32 = 0x2F80;
const STAIRS_BASE: i32 = 0x3000;
const LIFT_BASE: i32 = 0x3400;
const LOCKED_BASE: i32 = 0x3800;
const DOOR_BASE: i32 = 0x3C00;
const CEILING_BASE: i32 = 0x4000;
const FLOOR_BASE: i32 = 0x6000;
const DOOR_LINES: std::ops::Range<i32> = DOOR_BASE..CEILING_BASE;

/// Classic door travel per tic, which generalized speeds multiply.
const DOOR_SPEED_PER_TIC: f64 = 2.0;
const DOOR_WAIT_TICS: u32 = 150;

/// Decodes the trigger field shared by every generalized family.
fn trigger(raw: i32, monsters: bool) -> Trigger {
    let (activation, repeatable) = match raw & 0x7 {
        0 => (Activation::Walk, false),
        1 => (Activation::Walk, true),
        2 => (Activation::Switch, false),
        3 => (Activation::Switch, true),
        4 => (Activation::Gun, false),
        5 => (Activation::Gun, true),
        6 => (Activation::Manual, false),
        _ => (Activation::Manual, true),
    };
    Trigger {
        activation,
        repeatable,
        players: true,
        monsters,
        secret_stops_monsters: DOOR_LINES.contains(&raw),
        monsters_stall: false,
    }
}

/// Speed field (bits 3–4) as a multiple of the classic door speed.
fn door_speed(raw: i32) -> f64 {
    DOOR_SPEED_PER_TIC * f64::from(1 << ((raw >> 3) & 0x3)) * 35.0
}

fn door_target(trigger: Trigger) -> SectorTarget {
    if trigger.activation == Activation::Manual {
        SectorTarget::BackSector
    } else {
        SectorTarget::Tagged
    }
}

/// Translates a special already known to be in the generalized range.
pub(super) fn line_special(raw: i32) -> LineSpecial {
    match raw {
        CRUSHER_BASE..STAIRS_BASE => crusher(raw),
        STAIRS_BASE..LIFT_BASE => stairs(raw),
        LIFT_BASE..LOCKED_BASE => lift(raw),
        LOCKED_BASE..DOOR_BASE => locked_door(raw),
        DOOR_BASE..CEILING_BASE => door(raw),
        CEILING_BASE..FLOOR_BASE => ceiling(raw),
        _ => floor(raw),
    }
}

/// Floors and ceilings admit monsters only when they change nothing and
/// the model bit, reused as the monster bit, is set.
fn plane_trigger(raw: i32) -> Trigger {
    trigger(raw, surface_change(raw).is_none() && raw & 0x20 != 0)
}

/// Speed field (bits 3–4) as a multiple of `slowest`.
fn plane_speed(raw: i32, slowest: f64) -> f64 {
    slowest * f64::from(1 << ((raw >> 3) & 0x3))
}

/// Change field (bits 10–11) and model bit of floors and ceilings.
fn surface_change(raw: i32) -> Option<SurfaceChange> {
    let special = match (raw >> 10) & 0x3 {
        0 => return None,
        1 => SpecialChange::Clear,
        2 => SpecialChange::Keep,
        _ => SpecialChange::Copy,
    };
    let model = if raw & 0x20 != 0 {
        SurfaceModel::Neighbour
    } else {
        SurfaceModel::LineFront
    };
    Some(SurfaceChange { model, special, at_start: false })
}

fn plane_direction(raw: i32) -> PlaneDirection {
    if raw & 0x40 != 0 { PlaneDirection::Up } else { PlaneDirection::Down }
}

fn ceiling(raw: i32) -> LineSpecial {
    let target = match (raw >> 7) & 0x7 {
        0 => CeilingTarget::HighestCeiling,
        1 => CeilingTarget::LowestCeiling,
        2 => CeilingTarget::NextCeiling,
        3 => CeilingTarget::HighestFloor,
        4 => CeilingTarget::Floor,
        5 => CeilingTarget::UpperTexture,
        6 => CeilingTarget::By { units: 24 },
        _ => CeilingTarget::By { units: 32 },
    };
    LineSpecial {
        raw,
        trigger: Some(plane_trigger(raw)),
        action: LineAction::Ceiling(CeilingAction::Move(CeilingMove {
            direction: plane_direction(raw),
            target,
            speed: plane_speed(raw, CeilingMove::CLASSIC_SPEED),
            slows: false,
            crushing: raw & 0x1000 != 0,
            change: surface_change(raw),
        })),
    }
}

/// A crusher slows at a body only at the two slower speeds, below 3 units a
/// tic. Source: `T_MoveCeiling`.
fn crusher(raw: i32) -> LineSpecial {
    let speed = plane_speed(raw, CeilingMove::CLASSIC_SPEED);
    LineSpecial {
        raw,
        trigger: Some(trigger(raw, raw & 0x20 != 0)),
        action: LineAction::Ceiling(CeilingAction::Crush(CrusherAction {
            speed,
            slows: speed < 3.0 * CeilingMove::CLASSIC_SPEED,
            sound: if raw & 0x40 != 0 {
                CrusherSound::None
            } else {
                CrusherSound::Grinding
            },
        })),
    }
}

/// The stair field for the direction, which each run of the line flips.
const STAIRS_GO_UP: i32 = 0x100;

/// The number of generalized stairs that build the other way.
pub(crate) const fn reversed_stairs(raw: i32) -> i32 {
    raw ^ STAIRS_GO_UP
}

fn stairs(raw: i32) -> LineSpecial {
    let step = match (raw >> 6) & 0x3 {
        0 => 4.0,
        1 => 8.0,
        2 => 16.0,
        _ => 24.0,
    };
    // QUIRK: the two faster speeds are 8 and 16 times the slowest, not 4 and 8
    // times it as in the other families.
    let speed = FloorAction::CLASSIC_SPEED
        * match (raw >> 3) & 0x3 {
            0 => 0.25,
            1 => 0.5,
            2 => 2.0,
            _ => 4.0,
        };
    LineSpecial {
        raw,
        trigger: Some(trigger(raw, raw & 0x20 != 0)),
        action: LineAction::Stairs(StairAction {
            direction: if raw & STAIRS_GO_UP != 0 {
                PlaneDirection::Up
            } else {
                PlaneDirection::Down
            },
            step,
            speed,
            any_flat: raw & 0x200 != 0,
            alternates: true,
        }),
    }
}

/// Lifts start at twice the classic perpetual speed.
fn lift(raw: i32) -> LineSpecial {
    let target = match (raw >> 8) & 0x3 {
        0 => LiftTarget::LowestFloor,
        1 => LiftTarget::NextLowerFloor,
        2 => LiftTarget::LowestCeiling,
        _ => LiftTarget::Perpetual,
    };
    let wait_seconds = match (raw >> 6) & 0x3 {
        0 => 1.0,
        1 => 3.0,
        2 => 5.0,
        _ => 10.0,
    };
    LineSpecial {
        raw,
        trigger: Some(trigger(raw, raw & 0x20 != 0)),
        action: LineAction::Platform(PlatformAction::Lift(LiftAction {
            target,
            speed: plane_speed(raw, 2.0 * LiftAction::PERPETUAL.speed),
            wait_seconds,
        })),
    }
}

fn floor(raw: i32) -> LineSpecial {
    let target = match (raw >> 7) & 0x7 {
        0 => FloorTarget::HighestFloor,
        1 => FloorTarget::LowestFloor,
        2 => FloorTarget::NextFloor,
        3 => FloorTarget::LowestCeiling,
        4 => FloorTarget::Ceiling,
        5 => FloorTarget::LowerTexture,
        6 => FloorTarget::By { units: 24 },
        _ => FloorTarget::By { units: 32 },
    };
    LineSpecial {
        raw,
        trigger: Some(plane_trigger(raw)),
        action: LineAction::Floor(FloorAction {
            direction: plane_direction(raw),
            target,
            speed: plane_speed(raw, FloorAction::CLASSIC_SPEED),
            crushing: raw & 0x1000 != 0,
            change: surface_change(raw),
        }),
    }
}

fn door(raw: i32) -> LineSpecial {
    let trigger = trigger(raw, raw & 0x80 != 0);
    let kind = match (raw >> 5) & 0x3 {
        0 => DoorKind::OpenWaitClose,
        1 => DoorKind::OpenStay,
        2 => DoorKind::CloseWaitOpen,
        _ => DoorKind::CloseStay,
    };
    let wait = match (raw >> 8) & 0x3 {
        0 => 35,
        1 => DOOR_WAIT_TICS,
        2 => 2 * DOOR_WAIT_TICS,
        _ => 7 * DOOR_WAIT_TICS,
    };
    LineSpecial {
        raw,
        trigger: Some(trigger),
        action: LineAction::Door(DoorAction {
            target: door_target(trigger),
            kind,
            speed: door_speed(raw),
            wait_seconds: tics(wait),
            lock: None,
            reuse: ActiveDoorUse::Ignore,
        }),
    }
}

fn locked_door(raw: i32) -> LineSpecial {
    let trigger = trigger(raw, false);
    // With bit 9 set, a card and a skull of one colour are interchangeable.
    let by_color = raw & 0x200 != 0;
    let color = |color, item| KeyLock::Color {
        color,
        item: if by_color { KeyItem::Either } else { item },
    };
    let lock = match (raw >> 6) & 0x7 {
        0 => KeyLock::Any,
        1 => color(KeyColor::Red, KeyItem::Card),
        2 => color(KeyColor::Blue, KeyItem::Card),
        3 => color(KeyColor::Yellow, KeyItem::Card),
        4 => color(KeyColor::Red, KeyItem::Skull),
        5 => color(KeyColor::Blue, KeyItem::Skull),
        6 => color(KeyColor::Yellow, KeyItem::Skull),
        _ => KeyLock::All { by_color },
    };
    LineSpecial {
        raw,
        trigger: Some(trigger),
        action: LineAction::Door(DoorAction {
            target: door_target(trigger),
            kind: if raw & 0x20 != 0 {
                DoorKind::OpenStay
            } else {
                DoorKind::OpenWaitClose
            },
            speed: door_speed(raw),
            wait_seconds: tics(DOOR_WAIT_TICS),
            lock: Some(lock),
            reuse: ActiveDoorUse::Ignore,
        }),
    }
}

/// Translates a sector special at or above 32 under Boom rules.
///
/// Bits 0–4 select a classic light or timed-door effect, bits 5–6 the
/// damage (5, 10 or 20), bit 7 a secret, bit 8 friction and bit 9 pushers.
/// Classic damage and secret meanings of the low bits do not apply; type 4
/// in the low bits sets 20-point damage, as Boom does at level start.
pub(super) fn sector_special(raw: i32) -> SectorSpecial {
    let low = super::doom::sector_special(raw & 0x1F);
    let damage = if raw & 0x1F == 4 { 3 } else { (raw >> 5) & 0x3 };
    SectorSpecial {
        raw,
        light: low.light,
        timed_door: low.timed_door,
        damage: match damage {
            1 => Some((5, SuitProtection::Full)),
            2 => Some((10, SuitProtection::Full)),
            3 => Some((20, SuitProtection::Partial)),
            _ => None,
        }
        .map(|(amount, suit)| SectorDamage {
            amount,
            suit,
            ends_level: false,
        }),
        secret: raw & 0x80 != 0,
        friction: raw & 0x100 != 0,
        pushers: raw & 0x200 != 0,
        recognized: low.recognized && raw < 0x400,
    }
}
