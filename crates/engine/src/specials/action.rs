//! Format-independent meaning of line and sector specials.
//!
//! Every numbering scheme (classic Doom, Boom generalized, and later Hexen,
//! UDMF namespaces or MBF21 additions) translates into these types. Movers
//! and triggers act on this model only, so one effect implementation serves
//! every scheme that can express it.

use serde::{Deserialize, Serialize};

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
    pub(crate) const fn by_use(self) -> bool {
        matches!(self, Self::Switch | Self::Manual)
    }
}

/// Who caused a linedef activation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineActivator {
    /// The line was activated by a player.
    Player,
    /// The line was activated by a monster.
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
    /// Activation mode that controls when this trigger fires.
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
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SectorTarget {
    /// The sector behind the activated line.
    BackSector,
    /// Every sector carrying the activated line's tag.
    Tagged,
}

/// What a door does once activated.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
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
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum KeyColor {
    /// The red key color.
    Red,
    /// The blue key color.
    Blue,
    /// The yellow key color.
    Yellow,
}

/// Which key items of a colour satisfy a lock.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum KeyItem {
    /// The matching key card.
    Card,
    /// The matching key skull.
    Skull,
    /// Either the card or the skull of the colour.
    Either,
}

/// Keys a locked action requires.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum KeyLock {
    /// A lock requiring an item of one color.
    Color {
        /// Color required by the lock.
        color: KeyColor,
        /// Card, skull, or either accepted item.
        item: KeyItem,
    },
    /// Any one key.
    Any,
    /// Every key; with `by_color`, one item of each colour suffices.
    All {
        /// Whether one key of every color satisfies the lock.
        by_color: bool,
    },
}

/// What an active door does when its manual line is used again.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActiveDoorUse {
    /// A closing door reopens; an opening or waiting door closes.
    Reverse,
    /// The active door becomes this action and starts opening.
    Restart,
    /// Nothing happens while the sector is busy.
    Ignore,
}

/// A vertical door acting on sector ceilings.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct DoorAction {
    /// Sector or sectors affected by the door.
    pub target: SectorTarget,
    /// Door motion after activation.
    pub kind: DoorKind,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Pause at the top (or bottom for close-wait-open) in seconds.
    pub wait_seconds: f64,
    /// Required key, or `None` for an unlocked door.
    pub lock: Option<KeyLock>,
    /// Behavior when this door is already active.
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
    RaiseByAndChange {
        /// Height increase in map units.
        units: u16,
    },
    /// Raise to the next higher floor, copy the front flat, and clear the sector special.
    RaiseToNextAndChange,
    /// Stop active platforms selected by the line's tag.
    Stop,
}

/// A classic tagged-sector ceiling action.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum CeilingAction {
    /// Raise the ceiling first, then attempt to lower the floor.
    RaiseToHighestAndLowerFloor,
    /// Lower the ceiling until it reaches the floor.
    LowerToFloor,
    /// Lower to floor plus 8 without damage. Source: `lowerAndCrush`.
    LowerToFloorWithClearance,
    /// Repeat between the starting ceiling and floor plus 8, damaging occupants.
    CrushAndRaise,
    /// As [`Self::CrushAndRaise`] at twice its speed.
    FastCrushAndRaise,
    /// As [`Self::CrushAndRaise`] with a sound only at each reversal.
    SilentCrushAndRaise,
    /// Stop active crushers in tagged sectors.
    Stop,
}

impl CeilingAction {
    /// Whether the ceiling goes up and down and damages what it squeezes.
    pub(crate) const fn is_crusher(self) -> bool {
        matches!(
            self,
            Self::CrushAndRaise
                | Self::FastCrushAndRaise
                | Self::SilentCrushAndRaise
        )
    }
}

/// A chain of floors raised in steps from a tagged sector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StairAction {
    /// Build slow stairs in 8-unit steps.
    Slow8,
    /// Build fast stairs in 16-unit steps.
    Turbo16,
}

/// A floor movement applied to sectors selected by the linedef tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloorAction {
    /// Raise the floor by a fixed offset.
    RaiseBy {
        /// Height increase in map units.
        units: u16,
    },
    /// Raise and copy the front sector flat.
    RaiseByAndCopyFront {
        /// Height increase in map units.
        units: u16,
    },
    /// Raise to the sector ceiling.
    RaiseToCeiling,
    /// Raise toward the lowest neighboring ceiling and crush occupants.
    RaiseToLowestCeilingCrush,
    /// Raise by the height of the shortest adjacent lower texture.
    RaiseByLowerTexture,
    /// Raise to the next higher neighboring floor.
    RaiseToNextFloor {
        /// Whether the movement uses turbo speed.
        turbo: bool,
    },
    /// Lower to the lowest neighboring floor.
    LowerToLowest,
    /// Lower and copy the lowest neighbor's flat.
    LowerToLowestAndCopyNeighbour,
    /// Lower to the highest neighboring floor.
    LowerToHighest {
        /// Whether the movement uses turbo speed.
        turbo: bool,
    },
}

/// A light change applied to sectors selected by the linedef tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightAction {
    /// Set the sector light to this level.
    Set(u8),
    /// Match the brightest neighboring sector.
    BrightestNeighbour,
    /// Match the darkest neighboring sector.
    DarkestNeighbour,
    /// Start a slow strobe.
    StartSlowStrobe,
}

/// The route requested by a classic level exit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExitKind {
    /// Exit the current level normally.
    Normal,
    /// Exit through the secret route.
    Secret,
}

/// Effect families recognized but not yet modelled in detail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionFamily {
    /// The action affects sector floors.
    Floor,
    /// The action affects sector ceilings.
    Ceiling,
    /// The action affects sector platforms.
    Lift,
    /// The action builds stairs.
    Stairs,
    /// The action crushes between floor and ceiling.
    Crusher,
    /// A door form not yet expressed as a [`DoorAction`].
    Door,
}

/// Meaning of a line special under the active compatibility profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineAction {
    /// No special.
    None,
    /// Start a door action.
    Door(DoorAction),
    /// Start a ceiling action.
    Ceiling(CeilingAction),
    /// Start a floor action.
    Floor(FloorAction),
    /// Start a stair action.
    Stairs(StairAction),
    /// Start the donut floor action.
    Donut,
    /// Teleport the activating body.
    Teleport,
    /// Request a normal or secret exit.
    Exit(ExitKind),
    /// Start a platform action.
    Platform(PlatformAction),
    /// Apply a sector light action.
    Light(LightAction),
    /// Advances the front sidedef offset at the given rate.
    ScrollWall {
        /// Texture scroll speed in texels per tic.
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
    /// Typed effect performed when the line activates.
    pub action: LineAction,
}

impl LineSpecial {
    /// An action with no effect.
    pub const NONE: Self =
        Self { raw: 0, trigger: None, action: LineAction::None };

    pub(crate) const fn unknown(raw: i32) -> Self {
        Self { raw, trigger: None, action: LineAction::Unknown }
    }

    /// Whether the line carries any special, defined or not. Classic use traces
    /// stop at such lines. See the [example](crate::RuntimeLevel).
    #[must_use]
    pub const fn is_special(&self) -> bool {
        self.raw != 0
    }
}

/// Animated sector lighting.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LightEffect {
    /// Random flicker.
    Flicker,
    /// Strobe quickly.
    StrobeFast,
    /// Strobe slowly.
    StrobeSlow,
    /// Strobes that start in phase across sectors.
    SyncStrobeFast,
    /// Strobe slowly in sync with neighboring sectors.
    SyncStrobeSlow,
    /// Fade between light levels.
    Glow,
    /// Flicker like fire.
    FireFlicker,
}

/// Protection a radiation suit gives against sector damage.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SuitProtection {
    /// Apply full suit protection against sector damage.
    Full,
    /// Damage occasionally leaks through the suit.
    Partial,
    /// Apply no suit protection against sector damage.
    None,
}

/// Periodic damage to players standing on the floor.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SectorDamage {
    /// Hit points per damage interval.
    pub amount: u16,
    /// How a radiation suit modifies this damage.
    pub suit: SuitProtection,
    /// Disables god mode and ends the level at low health (classic type 11).
    pub ends_level: bool,
}

/// A door that a sector schedules for itself at level start.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum TimedDoor {
    /// Closes 30 seconds into the level.
    CloseAfter30Seconds,
    /// Opens five minutes into the level.
    RaiseAfter5Minutes,
}

/// A translated sector special.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SectorSpecial {
    /// Original sector special number.
    pub raw: i32,
    /// Optional light effect encoded by the special.
    pub light: Option<LightEffect>,
    /// Optional sector damage encoded by the special.
    pub damage: Option<SectorDamage>,
    /// Whether the sector counts as secret.
    pub secret: bool,
    /// Optional timed-door behavior encoded by the special.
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
    /// A special with no action or metadata.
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
