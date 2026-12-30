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

/// When and by whom a line special fires.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Trigger {
    /// Activation mode that controls when this trigger fires.
    pub activation: Activation,
    /// Whether the special survives activation.
    pub repeatable: bool,
    /// Whether players may activate it.
    pub players: bool,
    /// Whether monsters may activate it.
    pub monsters: bool,
    /// Whether a line flagged secret keeps monsters from activating it, as at
    /// doors they open and Boom's generalized doors.
    pub secret_stops_monsters: bool,
    /// Whether a monster walking into it uses it to no effect and stops
    /// there, as at classic locked manual doors 32 to 34.
    pub monsters_stall: bool,
}

impl Trigger {
    /// Whether `activator` fires it by `activation`, on a line that may be
    /// flagged secret.
    pub(crate) fn fires(
        self,
        activation: Activation,
        activator: LineActivator,
        secret: bool,
    ) -> bool {
        self.activation == activation
            && match activator {
                LineActivator::Player => self.players,
                LineActivator::Monster => {
                    self.monsters && !(secret && self.secret_stops_monsters)
                }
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

/// Where a lift travels, never the wrong way from its own floor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LiftTarget {
    /// Down to the lowest neighboring floor and back.
    LowestFloor,
    /// Down to the next lower neighboring floor and back.
    NextLowerFloor,
    /// Down to the lowest neighboring ceiling and back.
    LowestCeiling,
    /// Between the lowest and highest neighboring floors until stopped.
    /// Source: `perpetualRaise` and Boom's `genPerpetual`.
    Perpetual,
}

/// A floor that travels, waits and travels back.
///
/// ```
/// use redlink_engine::{
///     CompatibilityProfile, LiftTarget, LineAction, PlatformAction, decode_line_special,
/// };
/// use redlink_definitions::MapFormat;
///
/// let decode = |raw| decode_line_special(raw, MapFormat::Doom, CompatibilityProfile::DEFAULT);
/// let LineAction::Platform(PlatformAction::Lift(lift)) = decode(62).action else {
///     return Err("not a lift");
/// };
/// assert_eq!((lift.target, lift.speed), (LiftTarget::LowestFloor, 140.0));
/// assert_eq!(lift.wait_seconds, 3.0);
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftAction {
    /// Where the lift travels.
    pub target: LiftTarget,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Seconds the lift waits before it turns back.
    pub wait_seconds: f64,
}

impl LiftAction {
    /// Source: `downWaitUpStay`.
    pub(crate) const CLASSIC: Self = Self {
        target: LiftTarget::LowestFloor,
        speed: 4.0 * 35.0,
        wait_seconds: 3.0,
    };
    /// Source: `blazeDWUS`.
    pub(crate) const BLAZING: Self =
        Self { speed: 8.0 * 35.0, ..Self::CLASSIC };
    /// Source: `perpetualRaise`.
    pub(crate) const PERPETUAL: Self =
        Self { target: LiftTarget::Perpetual, speed: 35.0, ..Self::CLASSIC };
}

/// Where the floor of an elevator stops. The ceiling keeps its distance.
/// Source: Boom's `EV_DoElevator`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElevatorTarget {
    /// Up to the next higher neighboring floor.
    NextHigherFloor,
    /// Down to the next lower neighboring floor.
    NextLowerFloor,
    /// Level with the floor in front of the activating line, which calls the
    /// elevator there.
    LineFront,
}

/// A platform action applied to the sectors a line selects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlatformAction {
    /// Travel, wait and return, once or until stopped.
    Lift(LiftAction),
    /// Raise by a fixed offset and copy the triggering front flat.
    RaiseByAndChange {
        /// Height increase in map units.
        units: u16,
    },
    /// Raise to the next higher floor, copy the front flat, and clear the sector special.
    RaiseToNextAndChange,
    /// Put the floor at the ceiling, or back where it was, in one step.
    /// Source: Boom's `toggleUpDn`.
    Toggle,
    /// Stop active platforms selected by the line's tag.
    Stop,
}

/// A ceiling action applied to the sectors a line selects.
///
/// ```
/// use redlink_engine::{
///     CeilingAction, CeilingTarget, CompatibilityProfile, LineAction, decode_line_special,
/// };
/// use redlink_definitions::MapFormat;
///
/// let decode = |raw| decode_line_special(raw, MapFormat::Doom, CompatibilityProfile::DEFAULT);
/// let LineAction::Ceiling(CeilingAction::Move(lower)) = decode(41).action else {
///     return Err("not a move");
/// };
/// assert_eq!((lower.target, lower.speed), (CeilingTarget::Floor, 35.0));
/// let LineAction::Ceiling(CeilingAction::Crush(fast)) = decode(6).action else {
///     return Err("not a crusher");
/// };
/// assert_eq!((fast.speed, fast.slows), (70.0, false));
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CeilingAction {
    /// Move the ceiling once.
    Move(CeilingMove),
    /// Raise the ceiling to the highest around it, then try to lower the
    /// floor to the lowest. Source: `raiseToHighest`, special 40.
    RaiseAndLowerFloor,
    /// Raise the ceiling to the highest around it, or lower the floor to the
    /// lowest if no ceiling could start. Source: Boom's specials 166 and 186.
    RaiseOrLowerFloor,
    /// Go up and down between the ceiling's height and 8 units above the
    /// floor, damaging what is squeezed, until stopped.
    Crush(CrusherAction),
    /// Stop active ceilings in tagged sectors.
    Stop,
}

/// The height a ceiling moves to. A height the wrong way from where the
/// ceiling is gets it there at once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CeilingTarget {
    /// The highest neighboring ceiling.
    HighestCeiling,
    /// The lowest neighboring ceiling.
    LowestCeiling,
    /// The nearest neighboring ceiling in the direction of the move.
    NextCeiling,
    /// The highest neighboring floor.
    HighestFloor,
    /// The height of the shortest upper texture around, away from the start.
    UpperTexture,
    /// A fixed distance from the start.
    By {
        /// Distance in map units.
        units: u16,
    },
    /// The sector's own floor.
    Floor,
    /// 8 units above [`Self::Floor`]. Source: `lowerAndCrush`.
    AboveFloor,
}

/// One movement of a ceiling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CeilingMove {
    /// Which way the ceiling moves.
    pub direction: PlaneDirection,
    /// Where the move ends.
    pub target: CeilingTarget,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Whether the ceiling slows down once a body stops it.
    pub slows: bool,
    /// Whether the ceiling damages what it squeezes, rather than wait at it.
    pub crushing: bool,
    /// A new surface for the sector, if the move brings one.
    pub change: Option<SurfaceChange>,
}

impl CeilingMove {
    /// The classic ceiling speed, one unit per tic. Source: `CEILSPEED`.
    pub(crate) const CLASSIC_SPEED: f64 = 35.0;

    /// Raises the ceiling at the classic speed.
    pub(crate) const fn raise(target: CeilingTarget) -> Self {
        Self {
            direction: PlaneDirection::Up,
            target,
            speed: Self::CLASSIC_SPEED,
            slows: false,
            crushing: false,
            change: None,
        }
    }

    /// Lowers the ceiling at the classic speed.
    pub(crate) const fn lower(target: CeilingTarget) -> Self {
        Self { direction: PlaneDirection::Down, ..Self::raise(target) }
    }
}

/// What a crusher sounds like.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum CrusherSound {
    /// Grinds as it moves.
    Grinding,
    /// Clanks only where it turns. Source: `silentCrushAndRaise`.
    AtTurns,
    /// Makes no sound at all. Source: Boom's `genSilentCrusher`.
    None,
}

/// A ceiling that goes up and down and damages what it squeezes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct CrusherAction {
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Whether it slows down while it squeezes a body.
    pub slows: bool,
    /// What it sounds like.
    pub sound: CrusherSound,
}

impl CrusherAction {
    /// Source: `crushAndRaise`.
    pub(crate) const CLASSIC: Self = Self {
        speed: CeilingMove::CLASSIC_SPEED,
        slows: true,
        sound: CrusherSound::Grinding,
    };
    /// Source: `fastCrushAndRaise`.
    pub(crate) const FAST: Self = Self {
        speed: CeilingMove::CLASSIC_SPEED * 2.0,
        slows: false,
        ..Self::CLASSIC
    };
    /// Source: `silentCrushAndRaise`.
    pub(crate) const SILENT: Self =
        Self { sound: CrusherSound::AtTurns, ..Self::CLASSIC };
}

/// A chain of floors that move in steps, each one step farther than the one
/// before. It starts at each sector the line selects and goes on from the front
/// to the back of a line, as long as there is a next sector to step to.
///
/// ```
/// use redlink_engine::{CompatibilityProfile, LineAction, PlaneDirection, decode_line_special};
/// use redlink_definitions::MapFormat;
///
/// let special = decode_line_special(127, MapFormat::Doom, CompatibilityProfile::DEFAULT);
/// let LineAction::Stairs(turbo) = special.action else {
///     return Err("not stairs");
/// };
/// assert_eq!((turbo.direction, turbo.step, turbo.speed), (PlaneDirection::Up, 16.0, 140.0));
/// assert!(!turbo.any_flat && !turbo.alternates);
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StairAction {
    /// Whether the steps rise or sink.
    pub direction: PlaneDirection,
    /// Height of each step in map units.
    pub step: f64,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Whether the chain goes on into floors with another flat.
    pub any_flat: bool,
    /// Whether the line builds the other way the next time, for which the
    /// whole chain must be done. Source: Boom's `EV_DoGenStairs`.
    pub alternates: bool,
    /// Whether the steps crush under Boom's rules. Source: `turbo16`.
    pub crushes_in_boom: bool,
}

impl StairAction {
    /// Source: `build8`.
    pub(crate) const SLOW: Self = Self {
        direction: PlaneDirection::Up,
        step: 8.0,
        speed: FloorAction::CLASSIC_SPEED / 4.0,
        any_flat: false,
        alternates: false,
        crushes_in_boom: false,
    };
    /// Source: `turbo16`.
    pub(crate) const TURBO: Self = Self {
        step: 16.0,
        speed: FloorAction::CLASSIC_SPEED * 4.0,
        crushes_in_boom: true,
        ..Self::SLOW
    };
}

/// Which way a floor or ceiling moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaneDirection {
    /// Toward the ceiling.
    Up,
    /// Toward the floor.
    Down,
}

/// The height a floor moves to. A height the wrong way from where the floor
/// is gets it there at once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloorTarget {
    /// The highest neighboring floor.
    HighestFloor,
    /// 8 units above the highest neighboring floor, unless the floor is level
    /// with that already. Source: `turboLower`.
    AboveHighestFloor,
    /// The lowest neighboring floor, or the floor itself when it is lower.
    LowestFloor,
    /// The nearest neighboring floor in the direction of the move.
    NextFloor,
    /// The lowest neighboring ceiling, or the sector's own when it is lower.
    LowestCeiling,
    /// 8 units below [`Self::LowestCeiling`]. Source: `raiseFloorCrush`.
    BelowLowestCeiling,
    /// The sector's own ceiling.
    Ceiling,
    /// The height of the shortest lower texture around, away from the start.
    LowerTexture,
    /// A fixed distance from the start.
    By {
        /// Distance in map units.
        units: u16,
    },
}

/// Where a moving plane takes its new flat and sector special from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceModel {
    /// The sector in front of the activating line. Source: the trigger model.
    LineFront,
    /// The first neighbor at the height the move ends at, if there is one.
    /// Source: the numeric model.
    Neighbour,
}

/// What a surface change does to the sector's special.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpecialChange {
    /// Leaves it alone.
    Keep,
    /// Removes it.
    Clear,
    /// Takes the model's.
    Copy,
}

/// A new flat, and maybe special, for the sector a mover acts on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceChange {
    /// Where the new surface comes from.
    pub model: SurfaceModel,
    /// What happens to the sector's special.
    pub special: SpecialChange,
    /// Whether the change happens as the move starts, not as it ends.
    pub at_start: bool,
}

/// A floor movement applied to the sectors a line selects.
///
/// ```
/// use redlink_engine::{
///     CompatibilityProfile, FloorTarget, LineAction, PlaneDirection, decode_line_special,
/// };
/// use redlink_definitions::MapFormat;
///
/// let special = decode_line_special(38, MapFormat::Doom, CompatibilityProfile::DEFAULT);
/// let LineAction::Floor(floor) = special.action else { return Err("not a floor") };
/// assert_eq!(floor.direction, PlaneDirection::Down);
/// assert_eq!(floor.target, FloorTarget::LowestFloor);
/// assert_eq!((floor.speed, floor.crushing, floor.change), (35.0, false, None));
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorAction {
    /// Which way the floor moves.
    pub direction: PlaneDirection,
    /// Where the move ends.
    pub target: FloorTarget,
    /// Travel speed in map units per second.
    pub speed: f64,
    /// Whether the floor damages what it squeezes.
    pub crushing: bool,
    /// A new surface for the sector, if the move brings one.
    pub change: Option<SurfaceChange>,
}

impl FloorAction {
    /// The classic floor speed, one unit per tic. Source: `FLOORSPEED`.
    pub(crate) const CLASSIC_SPEED: f64 = 35.0;

    /// Raises the floor at the classic speed.
    pub(crate) const fn raise(target: FloorTarget) -> Self {
        Self {
            direction: PlaneDirection::Up,
            target,
            speed: Self::CLASSIC_SPEED,
            crushing: false,
            change: None,
        }
    }

    /// Lowers the floor at the classic speed.
    pub(crate) const fn lower(target: FloorTarget) -> Self {
        Self { direction: PlaneDirection::Down, ..Self::raise(target) }
    }

    /// The same move at four times its speed.
    pub(crate) const fn turbo(self) -> Self {
        Self { speed: self.speed * 4.0, ..self }
    }

    pub(crate) const fn crushing(self) -> Self {
        Self { crushing: true, ..self }
    }

    /// The same move with a surface copied from `model`, special included.
    pub(crate) const fn copying(
        self,
        model: SurfaceModel,
        at_start: bool,
    ) -> Self {
        let special = SpecialChange::Copy;
        Self {
            change: Some(SurfaceChange { model, special, at_start }),
            ..self
        }
    }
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

/// How a line teleports the body that crosses or uses it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeleportAction {
    /// To a teleport destination in a tagged sector, at rest on its floor,
    /// with fog at both ends. Source: `EV_Teleport`.
    Classic,
    /// To such a destination without fog, sound or pause, keeping the height
    /// above the floor and the momentum, which turns with the body. Source:
    /// Boom's `EV_SilentTeleport`.
    Silent,
    /// To the first other two-sided line with the same tag, silently too, at
    /// the same place along it. Source: Boom's `EV_SilentLineTeleport`.
    SilentLine {
        /// Whether to leave by the back of that line, not by its front.
        reversed: bool,
    },
}

/// The plane that a line lights by another sector. Source: Boom's
/// `floorlightsec` and `ceilinglightsec`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LitPlane {
    /// The floor of the tagged sectors.
    Floor,
    /// The ceiling of the tagged sectors.
    Ceiling,
}

/// The flats that a line with [`LineAction::PlaceFlats`] shifts or turns, among
/// those of the tagged sectors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacedFlats {
    /// The floors.
    Floor,
    /// The ceilings.
    Ceiling,
    /// The floors and the ceilings.
    Both,
}

/// What a line with [`LineAction::PlaceFlats`] does to flats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlatPlacement {
    /// Shifts them in its direction by its length.
    Shift,
    /// Turns them by its angle about the map's origin.
    Turn,
    /// Both. See [`PlacedFlat`](crate::PlacedFlat) for the order.
    ShiftAndTurn,
}

/// How a line pushes bodies for as long as the level runs, as hard as it is
/// long. Source: Boom's `P_SpawnPushers`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PushAction {
    /// In the line's direction, half as hard on the floor as in the air.
    Wind,
    /// In the line's direction, on the floor alone.
    Current,
    /// Away from a thing numbered 5001 or toward one numbered 5002, less with
    /// the distance.
    Point,
}

/// What a line scrolls for as long as the level runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollAction {
    /// The walls of its front side, along the line.
    Wall {
        /// Texels per tic; the texture moves left for positive ones.
        texels_per_tic: i8,
        /// Whether the back side scrolls along with the front, the same way
        /// across the map. Source: ID24's lines 2082 and 2083.
        both_sides: bool,
    },
    /// The walls of its front side, by that side's texture offsets each tic.
    WallByOffsets,
    /// The front walls of the other lines with its tag, by an eighth of the
    /// texture offsets of the line's own front side. Source: MBF21's lines 1024
    /// to 1026.
    TaggedWallsByOffsets {
        /// When they scroll.
        drive: ScrollDrive,
        /// Whether their back sides scroll along, as in [`Self::Wall`].
        /// Source: ID24's lines 2084 to 2086.
        both_sides: bool,
    },
    /// What has the line's tag, in the line's direction, by a 32nd of its
    /// length. Source: Boom's `P_SpawnScrollers`.
    Tagged {
        /// What scrolls.
        effect: ScrollEffect,
        /// When it scrolls.
        drive: ScrollDrive,
    },
}

/// What a line with [`ScrollAction::Tagged`] scrolls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollEffect {
    /// The ceilings of the tagged sectors.
    Ceiling,
    /// The floors of the tagged sectors.
    Floor {
        /// Whether the texture scrolls.
        scrolls: bool,
        /// Whether the floor carries what stands on it.
        carries: bool,
    },
    /// The front walls of the other lines with the tag.
    Walls,
}

/// When a line that scrolls what has its tag does so.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollDrive {
    /// All the time.
    Constant,
    /// While the floor or ceiling of the sector in front of the line moves,
    /// by its speed for each unit of that move.
    Displacement,
    /// All the time, once the floor or ceiling of the sector in front of the
    /// line has moved: each unit of that move changes the speed.
    Accelerative,
}

/// The route requested by a classic level exit.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ExitKind {
    /// Exit the current level normally.
    Normal,
    /// Exit through the secret route.
    Secret,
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
    /// Give the floor another flat and the sector another special without a
    /// move. [`SurfaceModel::Neighbour`] is the first neighbor level with the
    /// floor. Source: Boom's `EV_DoChange`.
    ChangeFloor(SurfaceModel),
    /// Start a stair action.
    Stairs(StairAction),
    /// Start the donut floor action.
    Donut,
    /// Teleport the activating body.
    Teleport(TeleportAction),
    /// Request a normal or secret exit.
    Exit(ExitKind),
    /// Request an exit that takes away what the player carries, health
    /// included. Source: ID24's lines 2069 to 2074.
    ResetExit(ExitKind),
    /// Play the song that a texture of the line's front side names. Source:
    /// ID24's lines 2057 to 2068 and 2087 to 2098.
    ChangeMusic(SongChange),
    /// Draw the sectors with the line's tag in the colormap that a texture of
    /// its front side names. Source: ID24's lines 2075 to 2081.
    SetColormap,
    /// Start elevators, which move floor and ceiling together.
    Elevator(ElevatorTarget),
    /// Start a platform action.
    Platform(PlatformAction),
    /// Apply a sector light action.
    Light(LightAction),
    /// Scroll textures or carry bodies from the start of the level.
    Scroll(ScrollAction),
    /// Give the sectors with the line's tag the friction of its length, as
    /// long as their type has Boom's friction bit. Source: `P_SpawnFriction`.
    Friction,
    /// Light a plane of the sectors with the line's tag by the sector in front
    /// of the line, from the start of the level.
    TransferLight(LitPlane),
    /// Draw the middle texture of the lines with the line's tag, or without a
    /// tag its own, translucent. Source: Boom's `tranlump`.
    Translucent,
    /// Give the sectors with the line's tag the upper texture of its front
    /// side as sky, `mirrored` as Doom's own sky or not. Source: MBF's
    /// `sector_t::sky`.
    TransferSky {
        /// Whether columns count counterclockwise, as in Doom's own sky.
        mirrored: bool,
    },
    /// Shift or turn the flats of the sectors with the line's tag from the
    /// start of the level. Source: ID24's lines 2048 to 2056.
    PlaceFlats(PlacedFlats, FlatPlacement),
    /// Give the sectors with the line's tag deep water: a second floor and
    /// ceiling, those of the sector in front of the line. Source: Boom's
    /// `heightsec`.
    TransferHeights,
    /// Push bodies from the start of the level, where the type of the sector
    /// with the line's tag has Boom's pusher bit.
    Push(PushAction),
    /// Not defined by the active profile; it has no effect.
    Unknown,
}

/// How a line changes the level's music.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SongChange {
    /// Whether the song starts over when it ends, instead of leaving silence.
    pub looping: bool,
    /// Whether a line that names no song brings back the level's own, instead
    /// of changing nothing.
    pub resets: bool,
}

impl LineAction {
    /// Whether the line ends the level.
    pub(crate) const fn exits(self) -> bool {
        matches!(self, Self::Exit(_) | Self::ResetExit(_))
    }

    /// Whether the line lets floors carry what stands on them.
    pub(crate) const fn carries(self) -> bool {
        matches!(
            self,
            Self::Scroll(ScrollAction::Tagged {
                effect: ScrollEffect::Floor { carries: true, .. },
                ..
            })
        )
    }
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

/// How the floor of a sector kills players at once, whatever their health.
/// Source: MBF21's alternate damage mode.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum DeadlyFloor {
    /// Only players without a radiation suit or invulnerability.
    Unprotected,
    /// Every player.
    Always,
    /// Every player, and the level ends by this exit.
    Exit(ExitKind),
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
    /// Whether the friction that lines give the sector works.
    pub friction: bool,
    /// Whether the wind, currents and points that push bodies work.
    pub pushers: bool,
    /// Whether and how the floor kills players.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadly_floor: Option<DeadlyFloor>,
    /// Whether the floor kills monsters that walk.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kills_monsters: bool,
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
        deadly_floor: None,
        kills_monsters: false,
        recognized: true,
    };
}
