//! Format-independent meaning of line and sector specials.
//!
//! Every numbering scheme (classic Doom, Boom generalized, and later Hexen,
//! UDMF namespaces or MBF21 additions) translates into these types. Movers
//! and triggers act on this model only, so one effect implementation serves
//! every scheme that can express it.

/// How a line special is activated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Activation {
    /// Crossing the line.
    Walk,
    /// Using the line; the switch texture changes.
    Switch,
    /// Using the line; acts on its own back sector without a switch
    /// texture (classic "manual" doors, Boom "push" triggers).
    Manual,
    /// Hitting the line with a hitscan attack.
    Gun,
}

impl Activation {
    /// Whether the player's use action activates this trigger.
    #[must_use]
    pub const fn by_use(self) -> bool {
        matches!(self, Self::Switch | Self::Manual)
    }
}

/// Who caused a linedef activation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineActivator {
    Player,
    Monster,
}

/// The scheme whose trigger completion rules apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TriggerRules {
    Classic,
    BoomGeneralized,
}

/// When and by whom a line special fires.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Trigger {
    pub(crate) rules: TriggerRules,
    pub activation: Activation,
    /// Whether the special survives activation.
    pub repeatable: bool,
    /// Whether players may activate it.
    pub players: bool,
    /// Whether monsters may activate it.
    pub monsters: bool,
    /// Whether a monster walking into it uses it to no effect and stops
    /// there, as at classic locked manual doors 32 to 34.
    pub monsters_stall: bool,
}

impl Trigger {
    pub(crate) fn by_classic_shot(self, shooter: LineActivator) -> bool {
        self.rules == TriggerRules::Classic
            && self.activation == Activation::Gun
            && match shooter {
                LineActivator::Player => self.players,
                LineActivator::Monster => self.monsters,
            }
    }

    /// Whether this trigger uses classic player crossing rules.
    pub(crate) fn by_classic_player_crossing(self) -> bool {
        self.by_classic_crossing(LineActivator::Player)
    }

    /// Whether `walker` may cross this trigger under classic rules.
    pub(crate) fn by_classic_crossing(self, walker: LineActivator) -> bool {
        self.rules == TriggerRules::Classic
            && self.activation == Activation::Walk
            && match walker {
                LineActivator::Player => self.players,
                LineActivator::Monster => self.monsters,
            }
    }
}

/// Sectors an action affects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SectorTarget {
    /// The sector behind the activated line.
    BackSector,
    /// Every sector carrying the activated line's tag.
    Tagged,
}

/// What a door does once activated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoorKind {
    /// Opens, waits, then closes.
    OpenWaitClose,
    /// Opens and stays open.
    OpenStay,
    /// Closes, waits, then reopens.
    CloseWaitOpen,
    /// Closes and stays closed.
    CloseStay,
}

/// Key colour of a lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyColor {
    Red,
    Blue,
    Yellow,
}

/// Which key items of a colour satisfy a lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyItem {
    Card,
    Skull,
    /// Either the card or the skull of the colour.
    Either,
}

/// Keys a locked action requires.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyLock {
    Color {
        color: KeyColor,
        item: KeyItem,
    },
    /// Any one key.
    Any,
    /// Every key; with `by_color`, one item of each colour suffices.
    All {
        by_color: bool,
    },
}

/// What an active door does when its manual line is used again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveDoorUse {
    /// A closing door reopens; an opening or waiting door closes.
    Reverse,
    /// The active door becomes this action and starts opening.
    Restart,
    /// Nothing happens while the sector is busy.
    Ignore,
}

/// A vertical door acting on sector ceilings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorAction {
    pub target: SectorTarget,
    pub kind: DoorKind,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Pause at the top (or bottom for close-wait-open) in seconds.
    pub wait_seconds: f64,
    pub lock: Option<KeyLock>,
    pub reuse: ActiveDoorUse,
}

/// A classic tagged-sector platform action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlatformAction {
    /// Descend to the lowest neighboring floor, wait, return and stop.
    DownWaitUpStay,
    /// As [`Self::DownWaitUpStay`] at twice its speed.
    BlazingDownWaitUpStay,
    /// Travel between surrounding floor bounds until stopped.
    PerpetualRaise,
    /// Raise by a fixed offset and copy the triggering front flat.
    RaiseByAndChange { units: u16 },
    /// Raise to the next higher floor, copy the front flat, and clear the sector special.
    RaiseToNextAndChange,
    /// Stop active platforms selected by the line's tag.
    Stop,
}

/// A classic tagged-sector ceiling action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CeilingAction {
    /// Raise the ceiling first, then attempt to lower the floor.
    RaiseToHighestAndLowerFloor,
    LowerToFloor,
    /// Lower to floor plus 8 without damage. Source: `lowerAndCrush`.
    LowerToFloorWithClearance,
    /// Repeat between the starting ceiling and floor plus 8, damaging occupants.
    CrushAndRaise,
    /// As [`Self::CrushAndRaise`] at twice its speed.
    FastCrushAndRaise,
    Stop,
}

impl CeilingAction {
    /// Whether the ceiling goes up and down and damages what it squeezes.
    pub(super) const fn is_crusher(self) -> bool {
        matches!(self, Self::CrushAndRaise | Self::FastCrushAndRaise)
    }
}

/// A chain of floors raised in steps from a tagged sector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StairAction {
    Slow8,
    Turbo16,
}

/// A floor movement applied to sectors selected by the linedef tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloorAction {
    RaiseBy {
        units: u16,
    },
    RaiseByAndCopyFront {
        units: u16,
    },
    RaiseToCeiling,
    /// Raise toward the lowest neighboring ceiling and crush occupants.
    RaiseToLowestCeilingCrush,
    RaiseByLowerTexture,
    RaiseToNextFloor {
        turbo: bool,
    },
    LowerToLowest,
    LowerToLowestAndCopyNeighbour,
    LowerToHighest {
        turbo: bool,
    },
}

/// A light change applied to sectors selected by the linedef tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightAction {
    Set(u8),
    BrightestNeighbour,
    DarkestNeighbour,
    StartSlowStrobe,
}

/// The route requested by a classic level exit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExitKind {
    Normal,
    Secret,
}

/// Effect families recognized but not yet modelled in detail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionFamily {
    Floor,
    Ceiling,
    Lift,
    Stairs,
    Crusher,
    /// A door form not yet expressed as a [`DoorAction`].
    Door,
}

/// Meaning of a line special under the active compatibility profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineAction {
    /// No special.
    None,
    Door(DoorAction),
    Ceiling(CeilingAction),
    Floor(FloorAction),
    Stairs(StairAction),
    Donut,
    Teleport,
    Exit(ExitKind),
    Platform(PlatformAction),
    Light(LightAction),
    /// Advances the front sidedef offset at the given rate.
    ScrollWall {
        texels_per_tic: u8,
    },
    /// Defined by the active profile but not yet modelled.
    Recognized(ActionFamily),
    /// Not defined by the active profile; it has no effect.
    Unknown,
}

/// A translated line special.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSpecial {
    /// Source special number, retained for diagnostics.
    pub raw: i32,
    /// `None` for continuous effects and undefined specials.
    pub trigger: Option<Trigger>,
    pub action: LineAction,
}

impl LineSpecial {
    pub const NONE: Self =
        Self { raw: 0, trigger: None, action: LineAction::None };

    pub(crate) const fn unknown(raw: i32) -> Self {
        Self { raw, trigger: None, action: LineAction::Unknown }
    }

    /// Whether the line carries any special, defined or not. Classic use
    /// traces stop at such lines.
    #[must_use]
    pub const fn is_special(&self) -> bool {
        self.raw != 0
    }
}

/// Animated sector lighting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightEffect {
    /// Random flicker.
    Flicker,
    StrobeFast,
    StrobeSlow,
    /// Strobes that start in phase across sectors.
    SyncStrobeFast,
    SyncStrobeSlow,
    Glow,
    FireFlicker,
}

/// Protection a radiation suit gives against sector damage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SuitProtection {
    Full,
    /// Damage occasionally leaks through the suit.
    Partial,
    None,
}

/// Periodic damage to players standing on the floor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SectorDamage {
    /// Hit points per damage interval.
    pub amount: u16,
    pub suit: SuitProtection,
    /// Disables god mode and ends the level at low health (classic type 11).
    pub ends_level: bool,
}

/// A door that a sector schedules for itself at level start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimedDoor {
    /// Closes 30 seconds into the level.
    CloseAfter30Seconds,
    /// Opens five minutes into the level.
    RaiseAfter5Minutes,
}

/// A translated sector special.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorSpecial {
    pub raw: i32,
    pub light: Option<LightEffect>,
    pub damage: Option<SectorDamage>,
    pub secret: bool,
    pub timed_door: Option<TimedDoor>,
    /// Boom friction from the sector's tagged transfer lines.
    pub friction: bool,
    /// Boom wind, current and point pushers.
    pub pushers: bool,
    /// Whether the active profile defines `raw`. Undefined values have no
    /// effect; classic engines would abort on some of them.
    pub recognized: bool,
}

impl SectorSpecial {
    pub const NONE: Self = Self {
        raw: 0,
        light: None,
        damage: None,
        secret: false,
        timed_door: None,
        friction: false,
        pushers: false,
        recognized: true,
    };
}
