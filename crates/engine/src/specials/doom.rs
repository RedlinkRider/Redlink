//! Classic Doom line and sector special numbering.
//!
//! Facts are taken from id Software's released Doom source (linuxdoom-1.10,
//! GPL-2.0): trigger classes from `P_CrossSpecialLine`, `P_ShootSpecialLine`
//! and `P_UseSpecialLine`; monster permissions from their monster checks;
//! door speeds and waits from `p_doors.c`; sector types from
//! `P_SpawnSpecials` and `P_PlayerInSpecialSector`. Version availability
//! follows the Unofficial Doom Specs, which mark 99–141 as new in 1.666.
//! Only facts are used; no code is copied or translated.

use super::action::StairAction;
use super::{
    Activation, ActiveDoorUse, CeilingAction, CeilingMove, CeilingTarget,
    CrusherAction, DoorAction, DoorKind, ExitKind, FloorAction, FloorTarget,
    KeyColor, KeyItem, KeyLock, LiftAction, LightAction, LightEffect,
    LineAction, LineSpecial, PlatformAction, ScrollAction, SectorDamage,
    SectorSpecial, SectorTarget, SuitProtection, SurfaceModel, TeleportAction,
    TimedDoor, Trigger,
};
use crate::clock::tics;
use crate::compat::CompatibilityProfile;

/// Classic door travel: 2 map units per tic.
const DOOR_SPEED: f64 = 2.0 * 35.0;
/// Classic blazing door travel: 8 map units per tic.
pub(crate) const BLAZING_DOOR_SPEED: f64 = 8.0 * 35.0;
const DOOR_WAIT_TICS: u32 = 150;
const CLOSE_THEN_OPEN_WAIT_TICS: u32 = 30 * 35;

/// An activation, and whether the line works more than once.
#[derive(Clone, Copy)]
pub(super) enum Class {
    W1,
    WR,
    S1,
    SR,
    G1,
    GR,
    /// Manual use, once.
    D1,
    /// Manual use, repeatable.
    DR,
}

pub(super) const fn trigger(class: Class, monsters: bool) -> Trigger {
    let (activation, repeatable) = match class {
        Class::W1 => (Activation::Walk, false),
        Class::WR => (Activation::Walk, true),
        Class::S1 => (Activation::Switch, false),
        Class::SR => (Activation::Switch, true),
        Class::G1 => (Activation::Gun, false),
        Class::GR => (Activation::Gun, true),
        Class::D1 => (Activation::Manual, false),
        Class::DR => (Activation::Manual, true),
    };
    Trigger {
        activation,
        repeatable,
        players: true,
        monsters,
        // Source: `P_UseSpecialLine`.
        secret_stops_monsters: matches!(
            activation,
            Activation::Manual | Activation::Switch
        ),
        monsters_stall: false,
    }
}

fn special(raw: i32, trigger: Trigger, action: LineAction) -> LineSpecial {
    LineSpecial { raw, trigger: Some(trigger), action }
}

#[derive(Clone, Copy)]
enum Door {
    /// Opens, waits and closes (`normal`).
    Raise,
    Open,
    Close,
    CloseThenOpen,
}

fn door(
    raw: i32,
    class: Class,
    door: Door,
    blazing: bool,
    lock: Option<KeyColor>,
) -> LineSpecial {
    let manual = matches!(class, Class::D1 | Class::DR);
    let (kind, wait) = match door {
        Door::Raise => (DoorKind::OpenWaitClose, DOOR_WAIT_TICS),
        Door::Open => (DoorKind::OpenStay, DOOR_WAIT_TICS),
        Door::Close => (DoorKind::CloseStay, DOOR_WAIT_TICS),
        Door::CloseThenOpen => {
            (DoorKind::CloseWaitOpen, CLOSE_THEN_OPEN_WAIT_TICS)
        }
    };
    // Classic manual raise doors reverse when used again. A second use of
    // a manual open-stay door starts a competing mover in classic engines;
    // Redlink restarts the active door instead.
    let reuse = match (manual, kind) {
        (true, DoorKind::OpenWaitClose) => ActiveDoorUse::Reverse,
        (true, _) => ActiveDoorUse::Restart,
        (false, _) => ActiveDoorUse::Ignore,
    };
    // Monsters use manual door 1, cross door 4 and shoot door 46.
    let monsters = lock.is_none() && matches!(raw, 1 | 4 | 46);
    let action = DoorAction {
        target: if manual {
            SectorTarget::BackSector
        } else {
            SectorTarget::Tagged
        },
        kind,
        speed: if blazing { BLAZING_DOOR_SPEED } else { DOOR_SPEED },
        wait_seconds: tics(wait),
        lock: lock.map(|color| KeyLock::Color { color, item: KeyItem::Either }),
        reuse,
    };
    let trigger = Trigger {
        monsters_stall: matches!(raw, 32..=34),
        ..trigger(class, monsters)
    };
    special(raw, trigger, LineAction::Door(action))
}

/// The door a boss death opens: tagged, blazing and staying open.
pub(crate) fn boss_death_door() -> DoorAction {
    DoorAction {
        target: SectorTarget::Tagged,
        kind: DoorKind::OpenStay,
        speed: BLAZING_DOOR_SPEED,
        wait_seconds: tics(DOOR_WAIT_TICS),
        lock: None,
        reuse: ActiveDoorUse::Ignore,
    }
}

/// The door a timed-door sector special runs: normal speed, waiting
/// before it closes again.
pub(crate) fn timed_door() -> DoorAction {
    DoorAction {
        kind: DoorKind::OpenWaitClose,
        speed: DOOR_SPEED,
        reuse: ActiveDoorUse::Reverse,
        ..boss_death_door()
    }
}

/// The door the last Commander Keen's death opens: tagged, at normal speed
/// and staying open.
pub(crate) fn keen_death_door() -> DoorAction {
    DoorAction { speed: DOOR_SPEED, ..boss_death_door() }
}

/// Translates a classic Doom line special.
pub(super) fn line_special(
    raw: i32,
    profile: CompatibilityProfile,
) -> LineSpecial {
    if raw >= 99 && !profile.has_doom_1666_specials() {
        return LineSpecial::unknown(raw);
    }
    use Class::{D1, DR, G1, GR, S1, SR, W1, WR};
    use FloorTarget::{
        AboveHighestFloor, BelowLowestCeiling, By, HighestFloor, LowerTexture,
        LowestCeiling, LowestFloor, NextFloor,
    };
    use KeyColor::{Blue, Red, Yellow};
    use LightAction::{
        BrightestNeighbour, DarkestNeighbour, Set, StartSlowStrobe,
    };
    use PlatformAction::Lift;
    use SurfaceModel::{LineFront, Neighbour};
    let (raise, lower) = (FloorAction::raise, FloorAction::lower);
    let floor = |class, action| {
        special(raw, trigger(class, false), LineAction::Floor(action))
    };
    let light = |class, action| {
        special(raw, trigger(class, false), LineAction::Light(action))
    };
    let platform = |class, action, monsters| {
        special(raw, trigger(class, monsters), LineAction::Platform(action))
    };
    use CeilingAction::Crush;
    let lower_to_floor =
        CeilingAction::Move(CeilingMove::lower(CeilingTarget::Floor));
    let squeeze_down = CeilingAction::Move(CeilingMove {
        slows: true,
        ..CeilingMove::lower(CeilingTarget::AboveFloor)
    });
    let ceiling = |class, action| {
        special(raw, trigger(class, false), LineAction::Ceiling(action))
    };
    let stairs = |class, action| {
        special(raw, trigger(class, false), LineAction::Stairs(action))
    };
    let exit = |class, kind| {
        special(raw, trigger(class, false), LineAction::Exit(kind))
    };
    let teleport = |class, players| {
        let trigger = Trigger { players, ..trigger(class, true) };
        special(raw, trigger, LineAction::Teleport(TeleportAction::Classic))
    };
    match raw {
        // Manual doors act on the line's back sector.
        1 => door(raw, DR, Door::Raise, false, None),
        26 => door(raw, DR, Door::Raise, false, Some(Blue)),
        27 => door(raw, DR, Door::Raise, false, Some(Yellow)),
        28 => door(raw, DR, Door::Raise, false, Some(Red)),
        31 => door(raw, D1, Door::Open, false, None),
        32 => door(raw, D1, Door::Open, false, Some(Blue)),
        33 => door(raw, D1, Door::Open, false, Some(Red)),
        34 => door(raw, D1, Door::Open, false, Some(Yellow)),
        117 => door(raw, DR, Door::Raise, true, None),
        118 => door(raw, D1, Door::Open, true, None),
        // Tagged doors.
        2 => door(raw, W1, Door::Open, false, None),
        3 => door(raw, W1, Door::Close, false, None),
        4 => door(raw, W1, Door::Raise, false, None),
        16 => door(raw, W1, Door::CloseThenOpen, false, None),
        29 => door(raw, S1, Door::Raise, false, None),
        42 => door(raw, SR, Door::Close, false, None),
        46 => door(raw, GR, Door::Open, false, None),
        50 => door(raw, S1, Door::Close, false, None),
        61 => door(raw, SR, Door::Open, false, None),
        63 => door(raw, SR, Door::Raise, false, None),
        75 => door(raw, WR, Door::Close, false, None),
        76 => door(raw, WR, Door::CloseThenOpen, false, None),
        86 => door(raw, WR, Door::Open, false, None),
        90 => door(raw, WR, Door::Raise, false, None),
        103 => door(raw, S1, Door::Open, false, None),
        105 => door(raw, WR, Door::Raise, true, None),
        106 => door(raw, WR, Door::Open, true, None),
        107 => door(raw, WR, Door::Close, true, None),
        108 => door(raw, W1, Door::Raise, true, None),
        109 => door(raw, W1, Door::Open, true, None),
        110 => door(raw, W1, Door::Close, true, None),
        111 => door(raw, S1, Door::Raise, true, None),
        112 => door(raw, S1, Door::Open, true, None),
        113 => door(raw, S1, Door::Close, true, None),
        114 => door(raw, SR, Door::Raise, true, None),
        115 => door(raw, SR, Door::Open, true, None),
        116 => door(raw, SR, Door::Close, true, None),
        99 => door(raw, SR, Door::Open, true, Some(Blue)),
        133 => door(raw, S1, Door::Open, true, Some(Blue)),
        134 => door(raw, SR, Door::Open, true, Some(Red)),
        135 => door(raw, S1, Door::Open, true, Some(Red)),
        136 => door(raw, SR, Door::Open, true, Some(Yellow)),
        137 => door(raw, S1, Door::Open, true, Some(Yellow)),
        // Floor planes with destinations derived from height alone.
        5 => floor(W1, raise(LowestCeiling)),
        91 => floor(WR, raise(LowestCeiling)),
        101 => floor(S1, raise(LowestCeiling)),
        64 => floor(SR, raise(LowestCeiling)),
        24 => floor(G1, raise(LowestCeiling)),
        119 => floor(W1, raise(NextFloor)),
        128 => floor(WR, raise(NextFloor)),
        18 => floor(S1, raise(NextFloor)),
        69 => floor(SR, raise(NextFloor)),
        130 => floor(W1, raise(NextFloor).turbo()),
        129 => floor(WR, raise(NextFloor).turbo()),
        131 => floor(S1, raise(NextFloor).turbo()),
        132 => floor(SR, raise(NextFloor).turbo()),
        58 => floor(W1, raise(By { units: 24 })),
        92 => floor(WR, raise(By { units: 24 })),
        140 => floor(S1, raise(By { units: 512 })),
        38 => floor(W1, lower(LowestFloor)),
        82 => floor(WR, lower(LowestFloor)),
        23 => floor(S1, lower(LowestFloor)),
        60 => floor(SR, lower(LowestFloor)),
        19 => floor(W1, lower(HighestFloor)),
        83 => floor(WR, lower(HighestFloor)),
        102 => floor(S1, lower(HighestFloor)),
        45 => floor(SR, lower(HighestFloor)),
        36 => floor(W1, lower(AboveHighestFloor).turbo()),
        98 => floor(WR, lower(AboveHighestFloor).turbo()),
        71 => floor(S1, lower(AboveHighestFloor).turbo()),
        70 => floor(SR, lower(AboveHighestFloor).turbo()),
        // Remaining floors and platforms requiring crushing or texture data.
        30 => floor(W1, raise(LowerTexture)),
        96 => floor(WR, raise(LowerTexture)),
        37 => floor(W1, lower(LowestFloor).copying(Neighbour, false)),
        84 => floor(WR, lower(LowestFloor).copying(Neighbour, false)),
        59 => floor(W1, raise(By { units: 24 }).copying(LineFront, true)),
        93 => floor(WR, raise(By { units: 24 }).copying(LineFront, true)),
        // Platforms that replace their flat at activation.
        14 => {
            platform(S1, PlatformAction::RaiseByAndChange { units: 32 }, false)
        }
        15 => {
            platform(S1, PlatformAction::RaiseByAndChange { units: 24 }, false)
        }
        66 => {
            platform(SR, PlatformAction::RaiseByAndChange { units: 24 }, false)
        }
        67 => {
            platform(SR, PlatformAction::RaiseByAndChange { units: 32 }, false)
        }
        20 => platform(S1, PlatformAction::RaiseToNextAndChange, false),
        22 => platform(W1, PlatformAction::RaiseToNextAndChange, false),
        47 => platform(G1, PlatformAction::RaiseToNextAndChange, false),
        68 => platform(SR, PlatformAction::RaiseToNextAndChange, false),
        95 => platform(WR, PlatformAction::RaiseToNextAndChange, false),
        56 => floor(W1, raise(BelowLowestCeiling).crushing()),
        55 => floor(S1, raise(BelowLowestCeiling).crushing()),
        65 => floor(SR, raise(BelowLowestCeiling).crushing()),
        94 => floor(WR, raise(BelowLowestCeiling).crushing()),
        // Classic down-wait-up, perpetual, and stop platform actions.
        10 => platform(W1, Lift(LiftAction::CLASSIC), true),
        88 => platform(WR, Lift(LiftAction::CLASSIC), true),
        21 => platform(S1, Lift(LiftAction::CLASSIC), false),
        62 => platform(SR, Lift(LiftAction::CLASSIC), false),
        53 => platform(W1, Lift(LiftAction::PERPETUAL), false),
        87 => platform(WR, Lift(LiftAction::PERPETUAL), false),
        54 => platform(W1, PlatformAction::Stop, false),
        89 => platform(WR, PlatformAction::Stop, false),
        120 => platform(WR, Lift(LiftAction::BLAZING), false),
        121 => platform(W1, Lift(LiftAction::BLAZING), false),
        122 => platform(S1, Lift(LiftAction::BLAZING), false),
        123 => platform(SR, Lift(LiftAction::BLAZING), false),
        40 => ceiling(W1, CeilingAction::RaiseAndLowerFloor),
        41 => ceiling(S1, lower_to_floor),
        43 => ceiling(SR, lower_to_floor),
        44 => ceiling(W1, squeeze_down),
        72 => ceiling(WR, squeeze_down),
        57 => ceiling(W1, CeilingAction::Stop),
        74 => ceiling(WR, CeilingAction::Stop),
        6 => ceiling(W1, Crush(CrusherAction::FAST)),
        25 => ceiling(W1, Crush(CrusherAction::CLASSIC)),
        141 => ceiling(W1, Crush(CrusherAction::SILENT)),
        49 => ceiling(S1, Crush(CrusherAction::CLASSIC)),
        73 => ceiling(WR, Crush(CrusherAction::CLASSIC)),
        77 => ceiling(WR, Crush(CrusherAction::FAST)),
        7 => stairs(S1, StairAction::SLOW),
        8 => stairs(W1, StairAction::SLOW),
        100 => stairs(W1, StairAction::TURBO),
        127 => stairs(S1, StairAction::TURBO),
        9 => special(raw, trigger(S1, false), LineAction::Donut),
        12 => light(W1, BrightestNeighbour),
        13 => light(W1, Set(255)),
        17 => light(W1, StartSlowStrobe),
        35 => light(W1, Set(35)),
        79 => light(WR, Set(35)),
        80 => light(WR, BrightestNeighbour),
        81 => light(WR, Set(255)),
        104 => light(W1, DarkestNeighbour),
        138 => light(SR, Set(255)),
        139 => light(SR, Set(35)),
        11 => exit(S1, ExitKind::Normal),
        51 => exit(S1, ExitKind::Secret),
        // Walk-over exits never clear their special.
        52 => exit(WR, ExitKind::Normal),
        124 => exit(WR, ExitKind::Secret),
        39 => teleport(W1, true),
        97 => teleport(WR, true),
        125 => teleport(W1, false),
        126 => teleport(WR, false),
        48 => LineSpecial {
            raw,
            trigger: None,
            action: LineAction::Scroll(ScrollAction::Wall {
                texels_per_tic: 1,
                both_sides: false,
            }),
        },
        _ => LineSpecial::unknown(raw),
    }
}

/// Translates a classic sector type. Values outside 1–17 are undefined;
/// classic engines abort when a player enters some of them.
pub(super) fn sector_special(raw: i32) -> SectorSpecial {
    let damage =
        |amount, suit| Some(SectorDamage { amount, suit, ends_level: false });
    let base = SectorSpecial { raw, ..SectorSpecial::NONE };
    match raw {
        0 => SectorSpecial::NONE,
        1 => SectorSpecial { light: Some(LightEffect::Flicker), ..base },
        2 => SectorSpecial { light: Some(LightEffect::StrobeFast), ..base },
        3 => SectorSpecial { light: Some(LightEffect::StrobeSlow), ..base },
        4 => SectorSpecial {
            light: Some(LightEffect::StrobeFast),
            damage: damage(20, SuitProtection::Partial),
            ..base
        },
        5 => SectorSpecial { damage: damage(10, SuitProtection::Full), ..base },
        7 => SectorSpecial { damage: damage(5, SuitProtection::Full), ..base },
        8 => SectorSpecial { light: Some(LightEffect::Glow), ..base },
        9 => SectorSpecial { secret: true, ..base },
        10 => SectorSpecial {
            timed_door: Some(TimedDoor::CloseAfter30Seconds),
            ..base
        },
        11 => SectorSpecial {
            damage: Some(SectorDamage {
                amount: 20,
                suit: SuitProtection::None,
                ends_level: true,
            }),
            ..base
        },
        12 => {
            SectorSpecial { light: Some(LightEffect::SyncStrobeSlow), ..base }
        }
        13 => {
            SectorSpecial { light: Some(LightEffect::SyncStrobeFast), ..base }
        }
        14 => SectorSpecial {
            timed_door: Some(TimedDoor::RaiseAfter5Minutes),
            ..base
        },
        16 => SectorSpecial {
            damage: damage(20, SuitProtection::Partial),
            ..base
        },
        17 => SectorSpecial { light: Some(LightEffect::FireFlicker), ..base },
        _ => SectorSpecial { recognized: false, ..base },
    }
}
