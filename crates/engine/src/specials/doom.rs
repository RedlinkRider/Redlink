//! Classic Doom line and sector special numbering.
//!
//! Facts are taken from id Software's released Doom source (linuxdoom-1.10,
//! GPL-2.0): trigger classes from `P_CrossSpecialLine`, `P_ShootSpecialLine`
//! and `P_UseSpecialLine`; monster permissions from their monster checks;
//! door speeds and waits from `p_doors.c`; sector types from
//! `P_SpawnSpecials` and `P_PlayerInSpecialSector`. Version availability
//! follows the Unofficial Doom Specs, which mark 99–141 as new in 1.666.
//! Only facts are used; no code is copied or translated.

use super::action::{StairAction, TriggerRules};
use super::clock::tics;
use super::{
    Activation, ActiveDoorUse, CeilingAction, DoorAction, DoorKind, ExitKind,
    FloorAction, KeyColor, KeyItem, KeyLock, LightAction, LightEffect,
    LineAction, LineSpecial, PlatformAction, SectorDamage, SectorSpecial,
    SectorTarget, SuitProtection, TimedDoor, Trigger,
};
use crate::compat::CompatibilityProfile;

/// Classic door travel: 2 map units per tic.
const DOOR_SPEED: f64 = 2.0 * 35.0;
/// Classic blazing door travel: 8 map units per tic.
const BLAZING_DOOR_SPEED: f64 = 8.0 * 35.0;
const DOOR_WAIT_TICS: u32 = 150;
const CLOSE_THEN_OPEN_WAIT_TICS: u32 = 30 * 35;

#[derive(Clone, Copy)]
enum Class {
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

const fn trigger(class: Class, monsters: bool) -> Trigger {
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
        rules: TriggerRules::Classic,
        activation,
        repeatable,
        players: true,
        monsters,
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
pub(super) fn boss_death_door() -> DoorAction {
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
pub(super) fn timed_door() -> DoorAction {
    DoorAction {
        kind: DoorKind::OpenWaitClose,
        speed: DOOR_SPEED,
        reuse: ActiveDoorUse::Reverse,
        ..boss_death_door()
    }
}

/// The door the last Commander Keen's death opens: tagged, at normal speed
/// and staying open.
pub(super) fn keen_death_door() -> DoorAction {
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
    use FloorAction::{
        LowerToHighest, LowerToLowest, RaiseBy, RaiseToCeiling,
        RaiseToNextFloor,
    };
    use KeyColor::{Blue, Red, Yellow};
    use LightAction::{
        BrightestNeighbour, DarkestNeighbour, Set, StartSlowStrobe,
    };
    let floor = |class, action| {
        special(raw, trigger(class, false), LineAction::Floor(action))
    };
    let light = |class, action| {
        special(raw, trigger(class, false), LineAction::Light(action))
    };
    let platform = |class, action, monsters| {
        special(raw, trigger(class, monsters), LineAction::Platform(action))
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
        5 => floor(W1, RaiseToCeiling),
        91 => floor(WR, RaiseToCeiling),
        101 => floor(S1, RaiseToCeiling),
        64 => floor(SR, RaiseToCeiling),
        24 => floor(G1, RaiseToCeiling),
        119 => floor(W1, RaiseToNextFloor { turbo: false }),
        128 => floor(WR, RaiseToNextFloor { turbo: false }),
        18 => floor(S1, RaiseToNextFloor { turbo: false }),
        69 => floor(SR, RaiseToNextFloor { turbo: false }),
        130 => floor(W1, RaiseToNextFloor { turbo: true }),
        129 => floor(WR, RaiseToNextFloor { turbo: true }),
        131 => floor(S1, RaiseToNextFloor { turbo: true }),
        132 => floor(SR, RaiseToNextFloor { turbo: true }),
        58 => floor(W1, RaiseBy { units: 24 }),
        92 => floor(WR, RaiseBy { units: 24 }),
        140 => floor(S1, RaiseBy { units: 512 }),
        38 => floor(W1, LowerToLowest),
        82 => floor(WR, LowerToLowest),
        23 => floor(S1, LowerToLowest),
        60 => floor(SR, LowerToLowest),
        19 => floor(W1, LowerToHighest { turbo: false }),
        83 => floor(WR, LowerToHighest { turbo: false }),
        102 => floor(S1, LowerToHighest { turbo: false }),
        45 => floor(SR, LowerToHighest { turbo: false }),
        36 => floor(W1, LowerToHighest { turbo: true }),
        98 => floor(WR, LowerToHighest { turbo: true }),
        71 => floor(S1, LowerToHighest { turbo: true }),
        70 => floor(SR, LowerToHighest { turbo: true }),
        // Remaining floors and platforms requiring crushing or texture data.
        30 => floor(W1, FloorAction::RaiseByLowerTexture),
        96 => floor(WR, FloorAction::RaiseByLowerTexture),
        37 => floor(W1, FloorAction::LowerToLowestAndCopyNeighbour),
        84 => floor(WR, FloorAction::LowerToLowestAndCopyNeighbour),
        59 => floor(W1, FloorAction::RaiseByAndCopyFront { units: 24 }),
        93 => floor(WR, FloorAction::RaiseByAndCopyFront { units: 24 }),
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
        56 => floor(W1, FloorAction::RaiseToLowestCeilingCrush),
        55 => floor(S1, FloorAction::RaiseToLowestCeilingCrush),
        65 => floor(SR, FloorAction::RaiseToLowestCeilingCrush),
        94 => floor(WR, FloorAction::RaiseToLowestCeilingCrush),
        // Classic down-wait-up, perpetual, and stop platform actions.
        10 | 88 => platform(
            if raw == 10 { W1 } else { WR },
            PlatformAction::DownWaitUpStay,
            true,
        ),
        21 | 62 => platform(
            if raw == 21 { S1 } else { SR },
            PlatformAction::DownWaitUpStay,
            false,
        ),
        53 | 87 => platform(
            if raw == 53 { W1 } else { WR },
            PlatformAction::PerpetualRaise,
            false,
        ),
        54 | 89 => platform(
            if raw == 54 { W1 } else { WR },
            PlatformAction::Stop,
            false,
        ),
        120 | 121 => platform(
            if raw == 120 { WR } else { W1 },
            PlatformAction::BlazingDownWaitUpStay,
            false,
        ),
        122 | 123 => platform(
            if raw == 122 { S1 } else { SR },
            PlatformAction::BlazingDownWaitUpStay,
            false,
        ),
        40 => special(
            raw,
            trigger(W1, false),
            LineAction::Ceiling(CeilingAction::RaiseToHighestAndLowerFloor),
        ),
        41 => special(
            raw,
            trigger(S1, false),
            LineAction::Ceiling(CeilingAction::LowerToFloor),
        ),
        43 => special(
            raw,
            trigger(SR, false),
            LineAction::Ceiling(CeilingAction::LowerToFloor),
        ),
        44 => special(
            raw,
            trigger(W1, false),
            LineAction::Ceiling(CeilingAction::LowerToFloorWithClearance),
        ),
        72 => special(
            raw,
            trigger(WR, false),
            LineAction::Ceiling(CeilingAction::LowerToFloorWithClearance),
        ),
        57 => special(
            raw,
            trigger(W1, false),
            LineAction::Ceiling(CeilingAction::Stop),
        ),
        74 => special(
            raw,
            trigger(WR, false),
            LineAction::Ceiling(CeilingAction::Stop),
        ),
        6 => special(
            raw,
            trigger(W1, false),
            LineAction::Ceiling(CeilingAction::FastCrushAndRaise),
        ),
        25 | 141 => special(
            raw,
            trigger(W1, false),
            LineAction::Ceiling(CeilingAction::CrushAndRaise),
        ),
        49 => special(
            raw,
            trigger(S1, false),
            LineAction::Ceiling(CeilingAction::CrushAndRaise),
        ),
        73 => special(
            raw,
            trigger(WR, false),
            LineAction::Ceiling(CeilingAction::CrushAndRaise),
        ),
        77 => special(
            raw,
            trigger(WR, false),
            LineAction::Ceiling(CeilingAction::FastCrushAndRaise),
        ),
        7 => special(
            raw,
            trigger(S1, false),
            LineAction::Stairs(StairAction::Slow8),
        ),
        8 => special(
            raw,
            trigger(W1, false),
            LineAction::Stairs(StairAction::Slow8),
        ),
        100 => special(
            raw,
            trigger(W1, false),
            LineAction::Stairs(StairAction::Turbo16),
        ),
        127 => special(
            raw,
            trigger(S1, false),
            LineAction::Stairs(StairAction::Turbo16),
        ),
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
        11 => {
            special(raw, trigger(S1, false), LineAction::Exit(ExitKind::Normal))
        }
        51 => {
            special(raw, trigger(S1, false), LineAction::Exit(ExitKind::Secret))
        }
        // Walk-over exits never clear their special.
        52 => {
            special(raw, trigger(WR, false), LineAction::Exit(ExitKind::Normal))
        }
        124 => {
            special(raw, trigger(WR, false), LineAction::Exit(ExitKind::Secret))
        }
        39 => special(raw, trigger(W1, true), LineAction::Teleport),
        97 => special(raw, trigger(WR, true), LineAction::Teleport),
        125 | 126 => special(
            raw,
            Trigger {
                players: false,
                ..trigger(if raw == 125 { W1 } else { WR }, true)
            },
            LineAction::Teleport,
        ),
        48 => LineSpecial {
            raw,
            trigger: None,
            action: LineAction::ScrollWall { texels_per_tic: 1 },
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
