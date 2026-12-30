//! Boom's line specials, numbered and generalized, and its sector specials.
//!
//! Bit layouts and parameters follow Boom's generalized-special definitions
//! as published in the prboom-plus sources (`p_spec.h`, `p_genlin.c`,
//! GPL-2.0-or-later). Only the documented facts are used.

use super::doom::{self, Class};
use super::{
    Activation, ActiveDoorUse, CeilingAction, CeilingMove, CeilingTarget,
    CrusherAction, CrusherSound, DeadlyFloor, DoorAction, DoorKind,
    ElevatorTarget, ExitKind, FloorAction, FloorTarget, KeyColor, KeyItem,
    KeyLock, LiftAction, LiftTarget, LineAction, LineSpecial, LitPlane,
    PlaneDirection, PlatformAction, PushAction, ScrollAction, ScrollDrive,
    ScrollEffect, SectorDamage, SectorSpecial, SectorTarget, SpecialChange,
    StairAction, SuitProtection, SurfaceChange, SurfaceModel, TeleportAction,
    Trigger,
};
use crate::clock::tics;
use crate::compat::CompatibilityProfile;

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

/// Translates a numbered line special that Boom added or changed. `None`
/// leaves the number to Doom's catalog.
///
/// Most give one of Doom's actions a trigger it lacked. Sources:
/// `P_CrossSpecialLine`, `P_UseSpecialLine` and `P_ShootSpecialLine` past
/// Doom's own cases, and Boom's reference (`BOOMREF.TXT`).
pub(super) fn numbered_line_special(
    raw: i32,
    profile: CompatibilityProfile,
) -> Option<LineSpecial> {
    use Class::{G1, S1, SR, W1, WR};
    let doom = |number| doom::line_special(number, profile).action;
    let raise_to_highest = LineAction::Ceiling(CeilingAction::Move(
        CeilingMove::raise(CeilingTarget::HighestCeiling),
    ));
    let lower = |target| {
        LineAction::Ceiling(CeilingAction::Move(CeilingMove::lower(target)))
    };
    let lower_to_ceiling = lower(CeilingTarget::LowestCeiling);
    let lower_to_floor = lower(CeilingTarget::HighestFloor);
    let raise_or_lower = LineAction::Ceiling(CeilingAction::RaiseOrLowerFloor);
    let floor_to_next =
        LineAction::Floor(FloorAction::lower(FloorTarget::NextFloor));
    let from_line = LineAction::ChangeFloor(SurfaceModel::LineFront);
    let from_neighbour = LineAction::ChangeFloor(SurfaceModel::Neighbour);
    let elevator = LineAction::Elevator;
    let toggle = LineAction::Platform(PlatformAction::Toggle);
    let (class, action) = match raw {
        // Doom's floor finds the sector taken by the ceiling, so Boom left
        // it out.
        40 => (W1, raise_to_highest),
        78 => (SR, from_neighbour),
        142 => (W1, doom(140)),
        143 => (W1, doom(15)),
        144 => (W1, doom(14)),
        145 => (W1, doom(41)),
        146 => (W1, doom(9)),
        147 => (WR, doom(140)),
        148 => (WR, doom(15)),
        149 => (WR, doom(14)),
        150 => (WR, doom(141)),
        151 => (WR, doom(40)),
        152 => (WR, doom(41)),
        153 => (W1, from_line),
        154 => (WR, from_line),
        155 => (WR, doom(9)),
        156 => (WR, doom(17)),
        157 => (WR, doom(104)),
        158 => (S1, doom(30)),
        159 => (S1, doom(37)),
        160 => (S1, doom(59)),
        161 => (S1, doom(58)),
        162 => (S1, doom(53)),
        163 => (S1, doom(54)),
        164 => (S1, doom(6)),
        165 => (S1, doom(141)),
        166 => (S1, raise_or_lower),
        167 => (S1, doom(44)),
        168 => (S1, doom(57)),
        169 => (S1, doom(12)),
        170 => (S1, doom(35)),
        171 => (S1, doom(13)),
        172 => (S1, doom(17)),
        173 => (S1, doom(104)),
        175 => (S1, doom(16)),
        176 => (SR, doom(30)),
        177 => (SR, doom(37)),
        178 => (SR, doom(140)),
        179 => (SR, doom(59)),
        180 => (SR, doom(58)),
        181 => (SR, doom(53)),
        182 => (SR, doom(54)),
        183 => (SR, doom(6)),
        184 => (SR, doom(25)),
        185 => (SR, doom(141)),
        186 => (SR, raise_or_lower),
        187 => (SR, doom(44)),
        188 => (SR, doom(57)),
        189 => (S1, from_line),
        190 => (SR, from_line),
        191 => (SR, doom(9)),
        192 => (SR, doom(12)),
        193 => (SR, doom(17)),
        194 => (SR, doom(104)),
        196 => (SR, doom(16)),
        197 => (G1, doom(11)),
        198 => (G1, doom(51)),
        199 => (W1, lower_to_ceiling),
        200 => (W1, lower_to_floor),
        201 => (WR, lower_to_ceiling),
        202 => (WR, lower_to_floor),
        203 => (S1, lower_to_ceiling),
        204 => (S1, lower_to_floor),
        205 => (SR, lower_to_ceiling),
        206 => (SR, lower_to_floor),
        211 => (SR, toggle),
        212 => (WR, toggle),
        219 => (W1, floor_to_next),
        220 => (WR, floor_to_next),
        221 => (S1, floor_to_next),
        222 => (SR, floor_to_next),
        213 => {
            let action = LineAction::TransferLight(LitPlane::Floor);
            return Some(untriggered(raw, action));
        }
        261 => {
            let action = LineAction::TransferLight(LitPlane::Ceiling);
            return Some(untriggered(raw, action));
        }
        223 => return Some(untriggered(raw, LineAction::Friction)),
        242 => return Some(untriggered(raw, LineAction::TransferHeights)),
        260 => return Some(untriggered(raw, LineAction::Translucent)),
        // MBF's, but nothing else has the numbers in Boom.
        271 | 272 => {
            let action = LineAction::TransferSky { mirrored: raw == 272 };
            return Some(untriggered(raw, action));
        }
        224 => {
            return Some(untriggered(raw, LineAction::Push(PushAction::Wind)));
        }
        225 => {
            return Some(untriggered(
                raw,
                LineAction::Push(PushAction::Current),
            ));
        }
        226 => {
            return Some(untriggered(raw, LineAction::Push(PushAction::Point)));
        }
        227 => (W1, elevator(ElevatorTarget::NextHigherFloor)),
        228 => (WR, elevator(ElevatorTarget::NextHigherFloor)),
        229 => (S1, elevator(ElevatorTarget::NextHigherFloor)),
        230 => (SR, elevator(ElevatorTarget::NextHigherFloor)),
        231 => (W1, elevator(ElevatorTarget::NextLowerFloor)),
        232 => (WR, elevator(ElevatorTarget::NextLowerFloor)),
        233 => (S1, elevator(ElevatorTarget::NextLowerFloor)),
        234 => (SR, elevator(ElevatorTarget::NextLowerFloor)),
        235 => (W1, elevator(ElevatorTarget::LineFront)),
        236 => (WR, elevator(ElevatorTarget::LineFront)),
        237 => (S1, elevator(ElevatorTarget::LineFront)),
        238 => (SR, elevator(ElevatorTarget::LineFront)),
        239 => (W1, from_neighbour),
        240 => (WR, from_neighbour),
        241 => (S1, from_neighbour),
        256 => (WR, doom(7)),
        257 => (WR, doom(100)),
        258 => (SR, doom(7)),
        259 => (SR, doom(100)),
        _ => {
            return numbered_teleport(raw)
                .or_else(|| numbered_scroll(raw, profile));
        }
    };
    let trigger = Some(doom::trigger(class, false));
    Some(LineSpecial { raw, trigger, action })
}

/// Translates a numbered teleport line that Boom added. Monsters may use
/// them, or only monsters.
fn numbered_teleport(raw: i32) -> Option<LineSpecial> {
    use Class::{S1, SR, W1, WR};
    use TeleportAction::{Classic, Silent, SilentLine};
    let to_front = SilentLine { reversed: false };
    let to_back = SilentLine { reversed: true };
    let (class, players, action) = match raw {
        174 => (S1, true, Classic),
        195 => (SR, true, Classic),
        207 => (W1, true, Silent),
        208 => (WR, true, Silent),
        209 => (S1, true, Silent),
        210 => (SR, true, Silent),
        243 => (W1, true, to_front),
        244 => (WR, true, to_front),
        262 => (W1, true, to_back),
        263 => (WR, true, to_back),
        264 => (W1, false, to_back),
        265 => (WR, false, to_back),
        266 => (W1, false, to_front),
        267 => (WR, false, to_front),
        268 => (W1, false, Silent),
        269 => (WR, false, Silent),
        _ => return None,
    };
    Some(LineSpecial {
        raw,
        trigger: Some(Trigger { players, ..doom::trigger(class, true) }),
        action: LineAction::Teleport(action),
    })
}

/// Translates a numbered line that Boom or MBF21 added to scroll. Source:
/// `P_SpawnScrollers`.
fn numbered_scroll(
    raw: i32,
    profile: CompatibilityProfile,
) -> Option<LineSpecial> {
    let (first, drive) = match raw {
        85 => {
            let left =
                ScrollAction::Wall { texels_per_tic: -1, both_sides: false };
            return Some(scroll(raw, left));
        }
        255 => return Some(scroll(raw, ScrollAction::WallByOffsets)),
        1024..=1026 if profile.has_mbf21_specials() => {
            let drive = match raw {
                1024 => ScrollDrive::Constant,
                1025 => ScrollDrive::Displacement,
                _ => ScrollDrive::Accelerative,
            };
            return Some(scroll(
                raw,
                ScrollAction::TaggedWallsByOffsets { drive, both_sides: false },
            ));
        }
        214..=218 => (214, ScrollDrive::Accelerative),
        245..=249 => (245, ScrollDrive::Displacement),
        250..=254 => (250, ScrollDrive::Constant),
        _ => return None,
    };
    let floor = |scrolls, carries| ScrollEffect::Floor { scrolls, carries };
    let effect = match raw - first {
        0 => ScrollEffect::Ceiling,
        1 => floor(true, false),
        2 => floor(false, true),
        3 => floor(true, true),
        _ => ScrollEffect::Walls,
    };
    Some(scroll(raw, ScrollAction::Tagged { effect, drive }))
}

const fn scroll(raw: i32, action: ScrollAction) -> LineSpecial {
    untriggered(raw, LineAction::Scroll(action))
}

/// A line that works from the start of the level.
const fn untriggered(raw: i32, action: LineAction) -> LineSpecial {
    LineSpecial { raw, trigger: None, action }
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
            crushes_in_boom: false,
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
///
/// MBF21 adds bit 12, which makes bits 5–6 select a way to kill instead of a
/// damage, and bit 13, a floor that kills walking monsters.
pub(super) fn sector_special(
    raw: i32,
    profile: CompatibilityProfile,
) -> SectorSpecial {
    let mbf21 = profile.has_mbf21_specials();
    let deadly_floor =
        (mbf21 && raw & 0x1000 != 0).then_some(match (raw >> 5) & 0x3 {
            0 => DeadlyFloor::Unprotected,
            1 => DeadlyFloor::Always,
            2 => DeadlyFloor::Exit(ExitKind::Normal),
            _ => DeadlyFloor::Exit(ExitKind::Secret),
        });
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
        .filter(|_| deadly_floor.is_none())
        .map(|(amount, suit)| SectorDamage {
            amount,
            suit,
            ends_level: false,
        }),
        secret: raw & 0x80 != 0,
        friction: raw & 0x100 != 0,
        pushers: raw & 0x200 != 0,
        deadly_floor,
        kills_monsters: mbf21 && raw & 0x2000 != 0,
        recognized: low.recognized && raw < if mbf21 { 0x4000 } else { 0x400 },
    }
}
