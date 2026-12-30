//! Engine-owned gameplay topology converted from a decoded map.

use super::load::LevelOptions;
use crate::compat::CompatibilityProfile;
use crate::level::{LineCrossing, PositionQueryInput};
use crate::random::GameplayRandom;
use crate::specials::{
    KeyColor, KeyItem, LineSpecial, SectorSpecial, decode_line_special,
};
use redlink_definitions::actors::{
    ActorClass, BossDeathSpecial, WeaponFlags, WeaponType,
};
use redlink_definitions::{
    BossAction, GameMission, LumpName, MapFormat, MapNodeChild,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use thiserror::Error;

mod actor;
mod blockmap;
mod bsp;
mod events;
mod grid;
mod line_candidates;
mod line_effect;
mod map_data;
mod moving;
mod parts;
mod saved;
mod sector_index;
mod sides;
mod sight;
mod spatial;
pub(crate) use line_candidates::LineCandidates;
pub(crate) use line_effect::LineEffect;
pub use saved::RestoreError;
pub(crate) use saved::SavedLevel;

#[cfg(test)]
use bsp::validate_bsp;
use grid::{LineGrid, ThingGrid};
use sector_index::SectorIndex;
use spatial::SectorBox;

use super::{BorrowedLight, Friction};
use actor::ActorArena;
pub use actor::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, RuntimeActor,
    RuntimeActorSpawn,
};
pub(crate) use actor::{Balance, MoveDirection, StateTic, spawn_angle_degrees};
use events::TicEvents;
pub(crate) use events::{DollHit, PlayerHit};
pub(crate) use moving::CeilingDirection;
use moving::MovingSectors;
use redlink_definitions::GameDefinitions;
use sides::Sides;
pub use sight::SightBody;

pub(crate) const TWO_SIDED: u32 = 0x0004;
const BLOCK_MONSTERS: u32 = 0x0002;
const SECRET: u32 = 0x0020;
const SOUND_BLOCK: u32 = 0x0040;
/// Boom's `ML_PASSUSE`.
const PASS_USE: u32 = 0x0200;
/// MBF21's `ML_BLOCKLANDMONSTERS`.
const BLOCK_LAND_MONSTERS: u32 = 0x1000;
/// MBF21's `ML_BLOCKPLAYERS`.
const BLOCK_PLAYERS: u32 = 0x2000;
const DOOM_THING_AMBUSH: u32 = 0x0008;
/// MBF's flag of a friendly monster. Source: `MTF_FRIEND`.
const MBF_THING_FRIEND: u32 = 0x0080;
const DOOM_THING_SKILL_FLAGS: u32 = 0x0007;
const DOOM_THING_NOT_SINGLE_PLAYER: u32 = 0x0010;
/// A horizontal position in Doom map coordinates.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapPoint {
    /// Horizontal map coordinate in Doom units.
    pub x: f64,
    /// Vertical map coordinate in Doom units.
    pub y: f64,
}

impl MapPoint {
    pub(crate) const fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// The point `distance` units away in the direction `angle_degrees`.
    pub(crate) fn ahead(self, angle_degrees: f64, distance: f64) -> Self {
        let (sin, cos) = angle_degrees.to_radians().sin_cos();
        Self { x: self.x + distance * cos, y: self.y + distance * sin }
    }

    /// The lower and upper corners of the square that reaches `reach` units
    /// from this point on each side.
    pub(crate) fn box_around(self, reach: f64) -> (Self, Self) {
        (
            Self { x: self.x - reach, y: self.y - reach },
            Self { x: self.x + reach, y: self.y + reach },
        )
    }
}

/// An index into [`RuntimeLevel`]'s mutable sector state.
#[derive(
    Clone,
    Copy,
    Debug,
    Deserialize,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub struct RuntimeSectorId(usize);

impl RuntimeSectorId {
    /// Sector index in decoded map order. See the [example](RuntimeLevel).
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A stable index for a thing in decoded map order.
#[derive(
    Clone,
    Copy,
    Debug,
    Deserialize,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub struct RuntimeThingId(usize);

impl RuntimeThingId {
    /// Thing index in decoded map order. See the [example](RuntimeLevel).
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// Classic Doom skill selection used to filter map things.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
#[repr(u8)]
pub enum SkillLevel {
    /// Easy skill, admitting things marked for either easy level.
    Baby = 1,
    /// Easy skill, admitting things marked for either easy level.
    Easy = 2,
    /// Normal skill.
    #[default]
    Medium = 3,
    /// Hard skill.
    Hard = 4,
    /// Hard skill, with the same map thing filter as Hard.
    Nightmare = 5,
}

impl SkillLevel {
    /// Converts the classic command-line skill number, defaulting to Normal.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn from_number(number: u8) -> Self {
        match number {
            1 => Self::Baby,
            2 => Self::Easy,
            4 => Self::Hard,
            5 => Self::Nightmare,
            _ => Self::Medium,
        }
    }

    /// Classic command-line skill number for this selection.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn number(self) -> u8 {
        self as u8
    }

    const fn spawn_flag(self) -> u32 {
        match self {
            Self::Baby | Self::Easy => 0x0001,
            Self::Medium => 0x0002,
            Self::Hard | Self::Nightmare => 0x0004,
        }
    }
}

/// Engine-owned placement data for one map thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeThing {
    /// Identifier of the original map thing.
    pub id: RuntimeThingId,
    /// Map position of this thing.
    pub position: MapPoint,
    /// Height above the containing floor supplied by the map format.
    pub height: f64,
    /// Doom editor angle in degrees.
    pub angle_degrees: u16,
    /// Doom editor number identifying the thing type.
    pub type_id: u16,
    /// Normalized Doom/Boom-MBF spawn flags.
    /// TODO: Apply Boom deathmatch and cooperative exclusion flags when
    /// multiplayer is supported; `thing_spawned` assumes single player.
    pub flags: u32,
    /// Sector containing the placed thing.
    pub sector: RuntimeSectorId,
}

impl RuntimeThing {
    /// Where the thing faces when it spawns: its map angle, rounded to one of
    /// eight directions. Source: `P_SpawnMapThing`.
    ///
    /// ```
    /// use redlink_engine::RuntimeThing;
    ///
    /// fn faces_north(thing: &RuntimeThing) -> bool {
    ///     thing.spawn_angle_degrees() == 90
    /// }
    /// ```
    #[must_use]
    pub fn spawn_angle_degrees(&self) -> u16 {
        spawn_angle_degrees(self.angle_degrees)
    }
}

/// Mutable state for one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSector {
    /// Current floor height in map units.
    pub floor_height: f64,
    /// Flat currently painted on the sector floor.
    pub floor_flat: Option<LumpName>,
    pub(crate) lower_texture_height: Option<u16>,
    pub(crate) upper_texture_height: Option<u16>,
    /// Current ceiling height in map units.
    pub ceiling_height: f64,
    /// Flat currently painted on the sector ceiling.
    pub ceiling_flat: Option<LumpName>,
    /// Light level; classic shading uses `0..=255` and clamps the rest.
    pub light_level: i32,
    /// Special translated under the level's compatibility profile.
    pub special: SectorSpecial,
    /// Tag that tagged line actions select this sector by.
    pub tag: i32,
    /// The line that gave the sector its colormap, and the side it was set off
    /// from: the upper texture of its front side names the colormap if that is
    /// the front, and else the lower one. A name of no colormap clears it.
    pub colormap: Option<LineCrossing>,
    /// Who monsters here last heard attacking. Source: `soundtarget`.
    pub(crate) sound_target: Option<ActorTarget>,
}

impl RuntimeSector {
    /// A fully lit sector with the given heights and no special or tag.
    #[cfg(test)]
    pub(crate) const fn new(floor_height: f64, ceiling_height: f64) -> Self {
        Self {
            floor_height,
            floor_flat: None,
            lower_texture_height: None,
            upper_texture_height: None,
            ceiling_height,
            ceiling_flat: None,
            light_level: 255,
            special: SectorSpecial::NONE,
            tag: 0,
            colormap: None,
            sound_target: None,
        }
    }

    /// The opening between this sector and `back`, across a line. Source:
    /// `P_LineOpening`.
    pub(crate) fn opening_with(&self, back: &Self) -> Opening {
        Opening {
            floor: self.floor_height.max(back.floor_height),
            ceiling: self.ceiling_height.min(back.ceiling_height),
        }
    }
}

/// The vertical gap through a two-sided line: from the higher floor to the
/// lower ceiling. Source: `openbottom`, `opentop`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opening {
    pub(crate) floor: f64,
    pub(crate) ceiling: f64,
}

impl Opening {
    /// Whether anything can pass: the ceiling is above the floor.
    pub(crate) fn is_open(self) -> bool {
        self.ceiling > self.floor
    }
}

/// A collision-relevant map boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeLine {
    /// Start point of the linedef.
    pub start: MapPoint,
    /// End point of the linedef.
    pub end: MapPoint,
    /// Sector on the linedef's front/right side.
    pub front: Option<RuntimeSectorId>,
    /// Sector on the linedef's back/left side.
    pub back: Option<RuntimeSectorId>,
    /// Normalized Doom linedef flags. Collision policy interprets these.
    pub flags: u32,
    /// Action special translated under the level's compatibility profile.
    pub special: LineSpecial,
    /// Sector tag that tagged actions on this line select.
    pub tag: i32,
    /// The map's index of the linedef's front sidedef.
    pub front_sidedef: Option<usize>,
    /// The texture offsets the map gives that sidedef, in map units to the
    /// right and down.
    pub front_offsets: [i32; 2],
    /// The map's index of the linedef's back sidedef.
    pub back_sidedef: Option<usize>,
}

impl RuntimeLine {
    /// The direction from the start to the end point, counter-clockwise from
    /// east.
    pub(crate) fn angle_radians(&self) -> f64 {
        (self.end.y - self.start.y).atan2(self.end.x - self.start.x)
    }

    /// Whether the line is flagged to block monsters, or those that do not
    /// float. Source: `ML_BLOCKMONSTERS`.
    pub(crate) const fn blocks_monster(&self, floats: bool) -> bool {
        self.flags & BLOCK_MONSTERS != 0
            || !floats && self.flags & BLOCK_LAND_MONSTERS != 0
    }

    /// Whether the line is flagged to block players alone.
    pub(crate) const fn blocks_players(&self) -> bool {
        self.flags & BLOCK_PLAYERS != 0
    }

    pub(crate) const fn has_two_sided_flag(&self) -> bool {
        self.flags & TWO_SIDED != 0
    }

    /// Whether the line is flagged to block sound: noise crosses only one
    /// such line. Source: `ML_SOUNDBLOCK`.
    pub(crate) const fn blocks_sound(&self) -> bool {
        self.flags & SOUND_BLOCK != 0
    }

    /// Whether the line is flagged secret, which also hides it from monsters.
    /// Source: `ML_SECRET`.
    pub(crate) const fn has_secret_flag(&self) -> bool {
        self.flags & SECRET != 0
    }

    /// Whether no opening can exist because the line has only one side.
    /// See the [example](RuntimeLevel).
    #[must_use]
    pub const fn is_one_sided(&self) -> bool {
        self.front.is_none() || self.back.is_none()
    }

    /// The sector across this line from `sector`, if the line has two sides
    /// and one of them is `sector`. A line with `sector` on both sides gives
    /// `sector` itself. Source: `getNextSector`.
    pub(crate) fn other_side(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<RuntimeSectorId> {
        match (self.front, self.back) {
            (Some(front), Some(back)) if front == sector => Some(back),
            (Some(front), Some(back)) if back == sector => Some(front),
            _ => None,
        }
    }
}

/// A player's initial map placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStart {
    /// Horizontal coordinates of the player start.
    pub position: MapPoint,
    /// Height above the containing floor supplied by the map format.
    pub height: f64,
    /// Doom editor angle in degrees.
    pub angle_degrees: u16,
    /// Sector containing the player start.
    pub sector: RuntimeSectorId,
}

/// One of Doom's four cooperative player slots.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
#[repr(u8)]
pub enum DoomPlayerNumber {
    /// Player one map thing (type 1).
    #[default]
    One = 1,
    /// Player two map thing (type 2).
    Two = 2,
    /// Player three map thing (type 3).
    Three = 3,
    /// Player four map thing (type 4).
    Four = 4,
}

impl DoomPlayerNumber {
    pub(crate) const fn index(self) -> usize {
        self as usize - 1
    }

    pub(crate) const fn from_thing_type(type_id: u16) -> Option<Self> {
        match type_id {
            1 => Some(Self::One),
            2 => Some(Self::Two),
            3 => Some(Self::Three),
            4 => Some(Self::Four),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TeleportDestination {
    pub(crate) id: RuntimeThingId,
    pub(crate) position: MapPoint,
    pub(crate) angle_degrees: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyPickup {
    pub(crate) id: RuntimeThingId,
    pub(crate) position: MapPoint,
    pub(crate) sector: RuntimeSectorId,
    pub(crate) color: KeyColor,
    pub(crate) item: KeyItem,
}

#[derive(Clone, Copy, Debug)]
struct RuntimeNode {
    origin: MapPoint,
    direction: MapPoint,
    right: MapNodeChild,
    left: MapNodeChild,
}

/// Collision-ready topology and mutable sector heights.
///
/// Rendering retains its own scene data. This type is deliberately small and
/// exposes only map-space geometry needed by simulation and collision.
///
/// Lines, sectors and things keep the numbers they have in the map:
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_definitions::GameDefinitions;
/// use redlink_engine::{CompatLevel, DoomPlayerNumber, RuntimeLevel};
///
/// let map = room::map();
/// let profile = RuntimeLevel::start_profile(&map, CompatLevel::Doom19);
/// let game = GameDefinitions::builtin();
/// let level = RuntimeLevel::start(&map, profile, game, &|_| None, &[], Default::default(), None)?;
/// assert_eq!((level.profile(), level.map_format()), (profile, Some(map.format)));
///
/// let start = level.player_start(DoomPlayerNumber::One).ok_or("no start")?;
/// assert_eq!(level.point_sector(start.position)?, start.sector);
/// let room = level.sector(start.sector).ok_or("no sector")?;
/// assert_eq!((room.floor_height, room.ceiling_height), (0.0, 128.0));
///
/// // Every line but the door is a wall.
/// assert_eq!(level.lines().filter(|line| line.is_one_sided()).count(), 6);
/// let door = level.line(2).ok_or("no line")?;
/// assert!(door.special.is_special());
/// let behind = door.back.ok_or("no sector")?;
/// assert_eq!(behind.index(), 1);
/// assert!(level.tagged_sectors(7).eq([behind]));
/// assert!(level.subsector_lines(1).eq([2, 4, 5, 6]));
/// assert_eq!(level.floor_flat(behind.index()), None);
/// assert_eq!(level.ceiling_flat(behind.index()), None);
/// assert_eq!(level.sectors().len(), 2);
///
/// // No sector has deep water.
/// assert_eq!(level.control_sector(start.sector), None);
/// assert_eq!(level.deep_water().count(), 0);
///
/// // No line lends a floor or ceiling here the light of another sector.
/// assert_eq!(level.borrowed_lights().count(), 0);
/// let light_of = |id| Some(level.sector(id)?.light_level);
/// assert_eq!(level.light_on_bodies(start.sector, light_of), Some(room.light_level));
///
/// for thing in level.things() {
///     assert_eq!(level.thing(thing.id), Some(thing));
///     let spawned = level.thing_spawned(thing.id);
///     println!("{}: number {}, {spawned}", thing.id.index(), thing.type_id);
///     // No floor of this level carries what lies on it.
///     assert!(!level.thing_is_loose(thing.id));
/// }
/// println!("the blockmap starts at {:?}", level.blockmap_origin());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct RuntimeLevel {
    lines: Vec<RuntimeLine>,
    initial_lines: Vec<RuntimeLine>,
    /// Lines whose front side shows a switch texture.
    switch_lines: BTreeSet<usize>,
    line_grid: LineGrid,
    overflow_lines: Vec<usize>,
    thing_grid: ThingGrid,
    overflow_blocking_things: Vec<usize>,
    sectors: Vec<RuntimeSector>,
    initial_sectors: Vec<RuntimeSector>,
    sector_boxes: Vec<Option<SectorBox>>,
    sector_index: SectorIndex,
    /// The friction lines give sectors, by sector index.
    pub(super) sector_friction: BTreeMap<usize, Friction>,
    /// The light of planes lit by another sector.
    pub(super) borrowed_lights: BTreeMap<usize, BorrowedLight>,
    /// The control sector of every sector with deep water.
    pub(super) water_controls: BTreeMap<usize, RuntimeSectorId>,
    subsector_sectors: Vec<RuntimeSectorId>,
    /// Linedef of every seg in seg order; `None` for a seg without one.
    seg_lines: Vec<Option<usize>>,
    /// Seg range of every subsector.
    subsector_segs: Vec<Range<usize>>,
    nodes: Vec<RuntimeNode>,
    player_starts: [Option<PlayerStart>; 4],
    things: Vec<RuntimeThing>,
    actors: ActorArena,
    skill: SkillLevel,
    monsters_enabled: bool,
    pub(super) fast: bool,
    pub(super) respawn: bool,
    collected_things: BTreeSet<RuntimeThingId>,
    /// Items and decorations on floors that carry, which are actors.
    loose_things: BTreeSet<RuntimeThingId>,
    thing_pickup_revision: u64,
    /// The map's record encoding; a level built in a test has none.
    map_format: Option<MapFormat>,
    teleport_destinations: BTreeMap<RuntimeSectorId, Vec<TeleportDestination>>,
    pub(crate) keys: Vec<KeyPickup>,
    initial_keys: Vec<KeyPickup>,
    profile: CompatibilityProfile,
    definitions: Definitions,
    random: GameplayRandom,
    /// Original REJECT bits: whether one sector can never see another.
    reject: Vec<u8>,
    /// What happened this world tic that others act on.
    events: TicEvents,
    /// Counted monsters killed this level. Source: `killcount`.
    kills: u32,
    /// The original blockmap grid's corner. Source: `bmaporgx`, `bmaporgy`.
    blockmap_origin: MapPoint,
    /// Whether this is MAP30, where monsters telefrag. Source: `gamemap`
    /// in `PIT_StompThing`.
    map30: bool,
    /// Secret sectors the player has stood in. Source: `secretcount`.
    found_secrets: u32,
    /// Tics since the level started. Source: `leveltime`.
    level_tics: u32,
    /// Where the player faces, in degrees, for the arch-vile's fire.
    player_angle_degrees: f64,
    /// Whether the player is invisible, which spoils monsters' aim.
    /// Source: `MF_SHADOW` on the player.
    player_shadow: bool,
    /// The flags of the weapon in the player's hand.
    player_weapon: WeaponFlags,
    /// Whether arch-viles raise crushed corpses as ghost monsters, as the
    /// original does. Source: Boom's `comp_vile`.
    ghost_monsters: bool,
    /// Weapons the game lacks, which the player never selects.
    missing_weapons: &'static [WeaponType],
    /// The game this map belongs to, which picks commercial rules such as
    /// the high death sound.
    mission: GameMission,
    /// Editor numbers of things the game lacks, which are not placed.
    pub(super) missing_things: &'static [u16],
    /// This map's boss death specials.
    boss_deaths: &'static [BossDeathSpecial],
    /// What a WAD has instead of them, but for what cannot work.
    pub(crate) boss_actions: Vec<BossAction>,
    /// The actors a tic steps, kept between tics so stepping allocates
    /// nothing.
    step_ids: Vec<ActorId>,
    /// Whether an actor had MBF's `TOUCHY` flag when the tic began, so moves
    /// look for touched ones only then.
    pub(crate) any_touchy: bool,
    /// Who can be on either side of a fight between monsters.
    pub(crate) sides: Sides,
    /// What moves, for monsters to watch out for.
    pub(crate) moving: MovingSectors,
    /// The tags whose sectors a line makes a lift.
    pub(crate) lift_tags: BTreeSet<i32>,
    brain: BossBrain,
}

/// The [definitions](GameDefinitions) something is played with. They take one
/// word in debug output, and only the same ones are equal.
#[derive(Clone, Copy)]
pub(crate) struct Definitions(pub(crate) &'static GameDefinitions);

impl Default for Definitions {
    fn default() -> Self {
        Self(GameDefinitions::builtin())
    }
}

impl PartialEq for Definitions {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Definitions {}

impl std::fmt::Debug for Definitions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GameDefinitions")
    }
}

/// The boss brain's spit cycle.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct BossBrain {
    /// The boss targets the spits cycle through. Source: `braintargets`.
    pub(crate) targets: Vec<ActorId>,
    /// Index of the boss target the next spit aims at. Source:
    /// `braintargeton`.
    pub(crate) next: usize,
    /// Toggled by each spit; on Easy skill only every other spit fires.
    /// Source: `easy`.
    pub(crate) spit_toggle: bool,
}

/// Failure while converting validated resource data into gameplay topology.
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeMapError {
    #[error("map {map} uses unsupported map encoding {format:?}")]
    /// Map data uses an unsupported format for runtime levels.
    UnsupportedMapFormat {
        /// Map marker name.
        map: String,
        /// Encoding of the decoded records.
        format: redlink_definitions::MapFormat,
    },
    #[error("map {map} has unsupported action game family {game:?}")]
    /// Map belongs to a game family without implemented actions.
    UnsupportedActionGame {
        /// Map marker name.
        map: String,
        /// Game whose action rules were requested.
        game: crate::compat::GameFamily,
    },
    #[error("linedef {line} references missing {role} vertex {vertex}")]
    /// A linedef references a vertex index that does not exist.
    MissingLineVertex {
        /// Offending linedef index.
        line: usize,
        /// Endpoint of the linedef.
        role: &'static str,
        /// Referenced vertex index.
        vertex: usize,
    },
    #[error("linedef {line} has a zero-length boundary")]
    /// A linedef has identical start and end points.
    ZeroLengthLine {
        /// Offending linedef index.
        line: usize,
    },
    #[error("linedef {line} references missing {side} sidedef {sidedef}")]
    /// A linedef references a sidedef index that does not exist.
    MissingSidedef {
        /// Offending linedef index.
        line: usize,
        /// Side of the linedef.
        side: &'static str,
        /// Sidedef index in the map.
        sidedef: usize,
    },
    #[error("sidedef {sidedef} references missing sector {sector}")]
    /// A sidedef references a sector index that does not exist.
    MissingSector {
        /// Sidedef index in the map.
        sidedef: usize,
        /// Referenced sector index.
        sector: usize,
    },
    #[error("subsector {subsector} has no segs")]
    /// A subsector contains no segments.
    EmptySubsector {
        /// Index of the affected subsector.
        subsector: usize,
    },
    #[error("subsector {subsector} references missing seg {seg}")]
    /// A subsector references a segment index that does not exist.
    MissingSubsectorSeg {
        /// Index of the affected subsector.
        subsector: usize,
        /// Referenced seg index.
        seg: usize,
    },
    #[error("subsector {subsector} cannot resolve a sector from seg {seg}")]
    /// A seg cannot establish the sector for its subsector.
    MissingSubsectorSector {
        /// Index of the affected subsector.
        subsector: usize,
        /// Referenced seg index.
        seg: usize,
    },
    #[error("BSP node {node} references missing {kind} {index}")]
    /// A BSP node references a child index that does not exist.
    MissingBspChild {
        /// Index of the affected BSP node.
        node: usize,
        /// Expected child type.
        kind: &'static str,
        /// Missing child index.
        index: usize,
    },
    #[error("BSP node {node} has a zero-length partition")]
    /// Retained for source compatibility. Loading now accepts zero-length
    /// partitions and no longer returns this error.
    ZeroLengthBspPartition {
        /// Index of the affected BSP node.
        node: usize,
    },
    #[error("BSP graph contains a cycle through node {node}")]
    /// The BSP child graph contains a cycle.
    BspCycle {
        /// Index of the affected BSP node.
        node: usize,
    },
    #[error("map has {subsectors} subsectors but no BSP root")]
    /// Several subsectors lack a BSP root.
    MissingBspRoot {
        /// Number of subsectors in the map.
        subsectors: usize,
    },
    #[error("thing {thing} has invalid coordinates or cannot be located")]
    /// A map thing has invalid coordinates or cannot be placed.
    InvalidThing {
        /// Index in the map thing list.
        thing: usize,
    },
}

/// Failure while locating a point in runtime topology.
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeLookupError {
    #[error("cannot locate a non-finite map point")]
    /// The query point contains a non-finite coordinate.
    NonFinitePoint,
    #[error("BSP traversal reached an invalid child")]
    /// BSP traversal reached an invalid child while locating a point.
    InvalidBspTraversal,
}

impl RuntimeLevel {
    /// Rules this level's specials were translated under.
    /// See the [example](Self).
    #[must_use]
    pub const fn profile(&self) -> CompatibilityProfile {
        self.profile
    }

    /// Switches this level's engine quirks while it runs.
    /// See the [example](crate::LevelOptions).
    pub const fn set_compatibility_flags(
        &mut self,
        flags: crate::compat::CompatibilityFlags,
    ) {
        self.profile.flags = flags;
    }

    #[cfg(test)]
    pub(crate) const fn set_infinitely_tall_things(&mut self, enabled: bool) {
        self.profile.flags.infinitely_tall_things = enabled;
    }

    #[cfg(test)]
    pub(crate) const fn set_classic_wall_sliding(&mut self, enabled: bool) {
        self.profile.flags.classic_wall_sliding = enabled;
    }

    /// Iterates over linedefs in map order. See the [example](Self).
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &RuntimeLine> {
        self.lines.iter()
    }

    /// Iterates all map things in decoded map order. See the [example](Self).
    pub fn things(&self) -> impl ExactSizeIterator<Item = &RuntimeThing> {
        self.things.iter()
    }

    /// Skill used by gameplay rules to filter classic Doom map things.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn skill(&self) -> SkillLevel {
        self.skill
    }

    /// Whether classic Doom monsters are spawned when starting a level.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn monsters_enabled(&self) -> bool {
        self.monsters_enabled
    }

    #[must_use]
    /// Options used when this level started.
    /// See the [example](crate::LevelOptions).
    pub const fn options(&self) -> LevelOptions {
        LevelOptions {
            skill: self.skill,
            no_monsters: !self.monsters_enabled,
            fast: self.fast,
            respawn: self.respawn,
        }
    }

    /// Whether monsters move and shoot fast. Source: `-fast` and Nightmare.
    pub(crate) const fn fast_monsters(&self) -> bool {
        self.fast || matches!(self.skill, SkillLevel::Nightmare)
    }

    /// Whether arch-viles raise crushed corpses as ghost monsters.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn ghost_monsters(&self) -> bool {
        self.ghost_monsters
    }

    /// Selects whether arch-viles raise crushed corpses as ghost monsters, as
    /// the original does, or with their full size, as Boom does.
    /// See the [example](crate::LevelOptions).
    pub const fn set_ghost_monsters(&mut self, enabled: bool) {
        self.ghost_monsters = enabled;
    }

    /// The actors, states, weapons and items this level is played with.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn definitions(&self) -> &'static GameDefinitions {
        self.definitions.0
    }

    /// Weapons the game lacks, which the player never selects.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn missing_weapons(&self) -> &'static [WeaponType] {
        self.missing_weapons
    }

    /// Sets the weapons the game lacks, as its edition lists them.
    /// See the [example](crate::LevelOptions).
    pub const fn set_missing_weapons(
        &mut self,
        weapons: &'static [WeaponType],
    ) {
        self.missing_weapons = weapons;
    }

    /// Whether the game is commercial, as Doom II, TNT and Plutonia are, and
    /// not the retail Doom. Source: `gamemode == commercial`.
    #[must_use]
    pub(crate) const fn is_commercial(&self) -> bool {
        !matches!(self.mission, GameMission::Doom)
    }

    /// Sets the game this map belongs to.
    pub(crate) const fn set_mission(&mut self, mission: GameMission) {
        self.mission = mission;
    }

    /// Sets where the player faces, in degrees.
    pub(crate) const fn set_player_angle_degrees(&mut self, degrees: f64) {
        self.player_angle_degrees = degrees;
    }

    /// Sets whether the player is invisible.
    pub(crate) const fn set_player_shadow(&mut self, shadow: bool) {
        self.player_shadow = shadow;
    }

    /// The flags of the weapon in the player's hand.
    pub(crate) const fn player_weapon(&self) -> WeaponFlags {
        self.player_weapon
    }

    /// Sets the flags of the weapon in the player's hand.
    pub(crate) const fn set_player_weapon(&mut self, flags: WeaponFlags) {
        self.player_weapon = flags;
    }

    /// How many gameplay random numbers the level has drawn, across new games.
    /// Developer tools compare it to see that a change draws the same numbers.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub const fn random_draws(&self) -> u64 {
        self.random.draws()
    }

    /// The level's gameplay random stream.
    pub(crate) const fn random_mut(&mut self) -> &mut GameplayRandom {
        &mut self.random
    }

    /// Where the player faces, in degrees.
    pub(crate) const fn player_angle_degrees(&self) -> f64 {
        self.player_angle_degrees
    }

    /// Whether the player is invisible, which spoils monsters' aim.
    pub(crate) const fn player_shadow(&self) -> bool {
        self.player_shadow
    }

    /// Whether this is MAP30, where monsters telefrag.
    pub(crate) const fn is_map30(&self) -> bool {
        self.map30
    }

    /// This map's boss death specials.
    pub(crate) const fn boss_deaths(&self) -> &'static [BossDeathSpecial] {
        self.boss_deaths
    }

    /// The boss brain's spit cycle.
    pub(crate) const fn boss_brain_mut(&mut self) -> &mut BossBrain {
        &mut self.brain
    }

    /// Counted monsters killed this level.
    pub(crate) const fn kills(&self) -> u32 {
        self.kills
    }

    /// Counts a killed monster.
    pub(crate) const fn count_kill(&mut self) {
        self.kills = self.kills.saturating_add(1);
    }

    /// World tics since the level began. Source: `leveltime`.
    pub(crate) const fn level_tics(&self) -> u32 {
        self.level_tics
    }

    #[cfg(test)]
    pub(crate) const fn set_level_tics(&mut self, tics: u32) {
        self.level_tics = tics;
    }

    /// Selects whether classic Doom monsters are spawned on new attempts.
    /// See the [example](crate::LevelOptions).
    pub fn set_monsters_enabled(&mut self, enabled: bool) {
        self.monsters_enabled = enabled;
    }

    /// Secret sectors found and secret sectors in the level, as classic
    /// `secretcount` and `totalsecret`. See the [example](crate::LevelOptions).
    #[must_use]
    pub fn secret_totals(&self) -> (u32, u32) {
        let total = self
            .initial_sectors
            .iter()
            .filter(|sector| sector.special.secret)
            .count();
        (self.found_secrets, u32::try_from(total).unwrap_or(u32::MAX))
    }

    /// Items picked up and items in the level, as classic `itemcount` and
    /// `totalitems`. See the [example](crate::LevelOptions).
    #[must_use]
    pub fn item_totals(&self) -> (u32, u32) {
        self.things()
            .filter(|thing| {
                self.thing_spawned(thing.id)
                    && self
                        .definitions()
                        .static_thing(thing.type_id)
                        .is_some_and(|definition| definition.flags.special)
            })
            .fold((0, 0), |(collected, total), thing| {
                (
                    collected + u32::from(self.thing_collected(thing.id)),
                    total + 1,
                )
            })
    }

    /// Counts the secret of `sector` as found and clears it, so it counts
    /// once. Source: case 9 of `P_PlayerInSpecialSector`.
    pub(crate) fn find_secret(&mut self, sector: RuntimeSectorId) {
        if let Some(sector) = self.sector_mut(sector)
            && sector.special.secret
        {
            sector.special.secret = false;
            self.found_secrets += 1;
        }
    }

    /// Starts a fresh level attempt at `skill`, restoring every map thing.
    /// See the [example](crate::LevelOptions).
    pub fn start_new_game(&mut self, skill: SkillLevel) {
        self.skill = skill;
        self.random.restart();
        self.lines.clone_from(&self.initial_lines);
        self.sectors.clone_from(&self.initial_sectors);
        self.keys.clone_from(&self.initial_keys);
        self.events.clear();
        self.kills = 0;
        self.found_secrets = 0;
        self.level_tics = 0;
        let actors: Vec<_> =
            self.actors.iter().map(|actor| actor.id()).collect();
        for actor in actors {
            self.actors.remove(actor);
        }
        self.collected_things.clear();
        self.spawn_map_actors();
        self.thing_pickup_revision = self.thing_pickup_revision.wrapping_add(1);
    }

    /// Spawns the actors the map places at the level's skill, without
    /// [monsters](Self::monster_allowed) when they are off, the voodoo dolls,
    /// which the original spawns at any skill, and the loose things.
    fn spawn_map_actors(&mut self) {
        if !self.is_classic_doom() {
            return;
        }
        self.loose_things = self.things_on_carrying_floors();
        self.loose_things.extend(self.lively_items());
        let doll_starts = self.voodoo_doll_starts();
        let placements: Vec<_> = self
            .things
            .iter()
            .filter(|thing| {
                doll_starts.contains(&thing.id)
                    || (self.thing_spawned(thing.id)
                        && (self.thing_is_loose(thing.id)
                            || self.monster_allowed(thing.type_id)))
            })
            .copied()
            .collect();
        for thing in placements {
            let spawned = match self.definitions().map_actor(thing.type_id) {
                Some(definition) => self.spawn_map_monster(&thing, definition),
                None if doll_starts.contains(&thing.id) => {
                    self.spawn_voodoo_doll(&thing)
                }
                None if self.thing_is_loose(thing.id) => {
                    let Some(definition) =
                        self.definitions().static_thing(thing.type_id)
                    else {
                        continue;
                    };
                    self.spawn_loose_thing(&thing, definition)
                }
                None => continue,
            };
            if let Err(error) = spawned {
                tracing::debug!(
                    thing = thing.id.index(),
                    editor_number = thing.type_id,
                    %error,
                    "actor could not be spawned"
                );
            }
        }
    }

    /// Whether the player's choice of monsters lets this editor number spawn:
    /// without them, no lost souls and nothing that counts as a kill. Source:
    /// `P_SpawnMapThing`.
    fn monster_allowed(&self, type_id: u16) -> bool {
        self.monsters_enabled
            || !self.definitions().map_actor(type_id).is_some_and(|actor| {
                actor.class == ActorClass::LostSoul || actor.flags.count_kill
            })
    }

    /// Whether the level comes from a Doom-format map; a level built in a
    /// test has no map.
    fn is_classic_doom(&self) -> bool {
        self.map_format == Some(MapFormat::Doom)
    }

    /// Whether the map thing is loose: an item or a decoration that a floor
    /// may carry, or an item that does more than
    /// [lie still](GameDefinitions::lies_still), so that an
    /// [actor](Self::actors) with its ID stands for it from the start of the
    /// level. The rest never move. See the [example](Self).
    #[must_use]
    pub fn thing_is_loose(&self, id: RuntimeThingId) -> bool {
        self.loose_things.contains(&id)
    }

    /// The actor that stands for the loose map thing `id`, if its middle is
    /// within `reach` of `position` along both axes.
    pub(crate) fn loose_actor_near(
        &self,
        id: RuntimeThingId,
        position: MapPoint,
        reach: f64,
    ) -> Option<&RuntimeActor> {
        let (min, max) = position.box_around(reach);
        self.actors.in_box(min, max).find(|actor| actor.map_thing == Some(id))
    }

    /// The items a patch gave states that act or end, or made shootable.
    fn lively_items(&self) -> Vec<RuntimeThingId> {
        let game = self.definitions();
        let lively = |thing: &&RuntimeThing| {
            game.static_thing(thing.type_id)
                .is_some_and(|definition| !game.lies_still(definition))
        };
        self.things.iter().filter(lively).map(|thing| thing.id).collect()
    }

    /// The items and decorations on the floors that carry when the level
    /// starts. Anything elsewhere never touches such a floor, as nothing else
    /// moves it.
    fn things_on_carrying_floors(&self) -> BTreeSet<RuntimeThingId> {
        let carrying: BTreeSet<_> = self
            .lines()
            .filter(|line| line.special.action.carries())
            .flat_map(|line| self.sectors_with_tag(line.tag))
            .collect();
        if carrying.is_empty() {
            return BTreeSet::new();
        }
        let stands_there = |thing: &&RuntimeThing| {
            self.definitions().static_thing(thing.type_id).is_some_and(
                |definition| {
                    let body = PositionQueryInput {
                        position: thing.position,
                        feet_z: thing.height,
                        radius: definition.radius,
                        height: definition.height,
                        ignore_actor: None,
                        missile: false,
                    };
                    !definition.flags.spawn_ceiling
                        && self
                            .sectors_reached(body)
                            .iter()
                            .any(|sector| carrying.contains(sector))
                },
            )
        };
        self.things.iter().filter(stands_there).map(|thing| thing.id).collect()
    }

    /// Whether this map thing exists in a single-player game at the selected
    /// Doom skill. See the [example](Self).
    #[must_use]
    pub fn thing_spawned(&self, id: RuntimeThingId) -> bool {
        let Some(thing) = self.thing(id) else { return false };
        if self.missing_things.contains(&thing.type_id) {
            return false;
        }
        !self.is_classic_doom()
            || (thing.flags & DOOM_THING_NOT_SINGLE_PLAYER == 0
                && thing.flags
                    & DOOM_THING_SKILL_FLAGS
                    & self.skill.spawn_flag()
                    != 0)
    }

    /// The record encoding of the map this level was built from; a level built
    /// in a test has none. See the [example](Self).
    #[must_use]
    pub const fn map_format(&self) -> Option<MapFormat> {
        self.map_format
    }

    /// Returns a map thing by its stable decoded-order identity.
    /// See the [example](Self).
    #[must_use]
    pub fn thing(&self, id: RuntimeThingId) -> Option<&RuntimeThing> {
        self.things.get(id.0)
    }

    /// Whether a nonrepeatable map Thing has been collected from this level.
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::{MapPoint, PlayerCommand};
    ///
    /// let mut world = room::world()?;
    /// let stimpack = world.level().things().last().ok_or("no thing")?.id;
    /// let revision = world.level().thing_pickup_revision();
    ///
    /// world.body_mut().apply_damage(20);
    /// assert!(world.teleport_player(MapPoint { x: 0.0, y: -48.0 }, 270));
    /// for _ in 0..35 {
    ///     let command = PlayerCommand { forward: 1.0, ..Default::default() };
    ///     world.tick(command, false);
    /// }
    /// assert!(world.level().thing_collected(stimpack));
    /// assert_ne!(world.level().thing_pickup_revision(), revision);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn thing_collected(&self, id: RuntimeThingId) -> bool {
        self.collected_things.contains(&id)
    }

    /// Changes only when a map Thing is collected; render adapters can avoid
    /// rebuilding static sprite instances on ordinary frames.
    /// See the [example](Self::thing_collected).
    #[must_use]
    pub const fn thing_pickup_revision(&self) -> u64 {
        self.thing_pickup_revision
    }

    /// Takes away the item that is actor `id`, which also counts as collected
    /// if the map placed it.
    pub(crate) fn collect_item_actor(&mut self, id: ActorId) {
        if let Some(item) = self.actors.remove(id) {
            self.collected_things.extend(item.map_thing);
            self.thing_pickup_revision =
                self.thing_pickup_revision.wrapping_add(1);
        }
    }

    pub(crate) fn mark_thing_collected(&mut self, id: RuntimeThingId) -> bool {
        if self.collected_things.insert(id) {
            self.thing_pickup_revision =
                self.thing_pickup_revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Returns the live floor flat by decoded sector index.
    /// See the [example](Self).
    #[must_use]
    pub fn floor_flat(&self, index: usize) -> Option<LumpName> {
        self.sectors.get(index)?.floor_flat
    }

    /// Returns the live ceiling flat by decoded sector index.
    /// See the [example](Self).
    #[must_use]
    pub fn ceiling_flat(&self, index: usize) -> Option<LumpName> {
        self.sectors.get(index)?.ceiling_flat
    }

    /// Returns one linedef by its stable index in [`Self::lines`] order.
    /// See the [example](Self).
    #[must_use]
    pub fn line(&self, index: usize) -> Option<&RuntimeLine> {
        self.lines.get(index)
    }

    /// Whether the front side of the line shows a switch texture, which a
    /// press exchanges with a click.
    #[must_use]
    pub(crate) fn has_switch_texture(&self, line: usize) -> bool {
        self.switch_lines.contains(&line)
    }

    /// Removes a line's action special, as one-shot activations do.
    pub(crate) fn clear_line_special(&mut self, index: usize) {
        self.set_line_special(index, 0);
    }

    /// Gives a line the special numbered `raw`.
    pub(crate) fn set_line_special(&mut self, index: usize, raw: i32) {
        let format = self.map_format.unwrap_or(MapFormat::Doom);
        let special = decode_line_special(raw, format, self.profile);
        if let Some(line) = self.lines.get_mut(index) {
            line.special = special;
        }
    }

    /// Sectors a tagged action on a line with `tag` selects, in sector order,
    /// following the profile's zero-tag rule. See the [example](Self).
    pub fn tagged_sectors(
        &self,
        tag: i32,
    ) -> impl Iterator<Item = RuntimeSectorId> + '_ {
        let selects =
            tag != 0 || self.profile.zero_tag_selects_untagged_sectors();
        self.sectors_with_tag(tag).filter(move |_| selects)
    }

    /// Sectors with `tag`, those without one too if it is 0. Light actions
    /// and teleports select them so under every profile. Source: Boom's `P_CheckTag`.
    pub(crate) fn sectors_with_tag(
        &self,
        tag: i32,
    ) -> impl Iterator<Item = RuntimeSectorId> + '_ {
        self.sector_index.with_tag(tag)
    }

    /// Whether a use that reaches the special `line` goes on to the lines
    /// behind it.
    pub(crate) fn passes_use(&self, line: &RuntimeLine) -> bool {
        self.profile.has_pass_use_flag() && line.flags & PASS_USE != 0
    }

    /// The first teleport destination, in thing order, of the first sector
    /// with `tag` that has one. Source: Boom's `P_TeleportDestination`.
    pub(crate) fn teleport_destination(
        &self,
        tag: i32,
    ) -> Option<TeleportDestination> {
        self.sectors_with_tag(tag).find_map(|sector| {
            self.teleport_destinations
                .get(&sector)?
                .iter()
                .find(|destination| self.thing_spawned(destination.id))
                .copied()
        })
    }

    /// Identifier of the sector at `index` in decoded map order.
    pub(crate) fn sector_id(&self, index: usize) -> Option<RuntimeSectorId> {
        (index < self.sectors.len()).then_some(RuntimeSectorId(index))
    }

    #[must_use]
    /// Looks up a runtime sector by its identifier. See the [example](Self).
    pub fn sector(&self, id: RuntimeSectorId) -> Option<&RuntimeSector> {
        self.sectors.get(id.0)
    }

    /// Iterates mutable sector state in sector index order.
    /// See the [example](Self).
    pub fn sectors(&self) -> impl ExactSizeIterator<Item = &RuntimeSector> {
        self.sectors.iter()
    }

    /// The sector across each line of `sector` that has a back side, once
    /// per line, in line order. The two-sided flag is not checked, as in
    /// Helion.
    pub(crate) fn neighbours(
        &self,
        sector: RuntimeSectorId,
    ) -> impl Iterator<Item = &RuntimeSector> + '_ {
        // QUIRK: a line with `sector` on both sides makes it its own neighbor,
        // as in `getNextSector`. Not in Boom.
        let itself = self.profile.sectors_neighbor_themselves();
        self.lines_around(sector)
            .filter_map(move |line| line.other_side(sector))
            .filter(move |&neighbour| itself || neighbour != sector)
            .filter_map(|neighbour| self.sector(neighbour))
    }

    /// The lines with `sector` on a side, in line order.
    pub(crate) fn lines_around(
        &self,
        sector: RuntimeSectorId,
    ) -> impl Iterator<Item = &RuntimeLine> + '_ {
        let lines = self.sector_index.lines_around(sector);
        lines.iter().filter_map(|&line| self.line(line))
    }

    /// The front and back sectors of `line`, if it has both.
    pub(crate) fn line_sectors(
        &self,
        line: &RuntimeLine,
    ) -> Option<(&RuntimeSector, &RuntimeSector)> {
        self.sector(line.front?).zip(self.sector(line.back?))
    }

    /// Every sector in map order, to change.
    pub(crate) fn sectors_mut(
        &mut self,
    ) -> impl ExactSizeIterator<Item = &mut RuntimeSector> {
        self.sectors.iter_mut()
    }

    /// The box around `sector`'s lines, or `None` for a sector with none.
    pub(crate) fn sector_box(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<SectorBox> {
        self.sector_boxes.get(sector.index()).copied().flatten()
    }

    pub(crate) fn sector_mut(
        &mut self,
        id: RuntimeSectorId,
    ) -> Option<&mut RuntimeSector> {
        self.sectors.get_mut(id.0)
    }

    /// Linedefs of a subsector's segs, in seg order; empty for an unknown
    /// subsector. See the [example](Self).
    pub fn subsector_lines(
        &self,
        subsector: usize,
    ) -> impl Iterator<Item = usize> + '_ {
        self.subsector_segs
            .get(subsector)
            .and_then(|segs| self.seg_lines.get(segs.clone()))
            .into_iter()
            .flatten()
            .filter_map(|line| *line)
    }

    /// Returns the last map placement for the selected Doom player slot.
    /// See the [example](Self).
    #[must_use]
    pub fn player_start(
        &self,
        player: DoomPlayerNumber,
    ) -> Option<PlayerStart> {
        self.player_starts.get(player.index()).copied().flatten()
    }
}

#[cfg(test)]
mod tests;

impl RuntimeLevel {
    /// Drains pending sounds in tic order. The queue retains up to 32 sounds
    /// between drains and drops further sounds when full.
    /// See the [example](crate::World).
    pub fn take_sound_events(
        &mut self,
    ) -> impl Iterator<Item = SoundEvent> + use<> {
        std::mem::take(&mut self.events.sounds).into_iter().flatten()
    }

    /// Current map position of a sound origin, for sounds that follow their
    /// source. Read-only.
    ///
    /// An actor gives its position while the actor exists; a stale ID gives
    /// `None`. A sector gives the center of its bounds. The player and
    /// anonymous sounds have no position here, so the caller keeps the last
    /// position it knew. See the [example](crate::World).
    #[must_use]
    pub fn sound_origin_position(
        &self,
        origin: SoundOrigin,
    ) -> Option<MapPoint> {
        match origin {
            SoundOrigin::Actor(id) => {
                self.actor(id).map(|actor| actor.position())
            }
            SoundOrigin::Sector(sector) => self.sector_sound_position(sector),
            SoundOrigin::Player | SoundOrigin::Anonymous => None,
        }
    }

    /// Plays a sound from the player, centered. Source: `S_StartSound`
    /// with `player->mo` as the origin.
    pub(crate) fn emit_player_sound(
        &mut self,
        sound: redlink_definitions::SoundEffect,
    ) {
        self.emit_sound(SoundEvent {
            effect: sound,
            origin: SoundOrigin::Player,
            position: None,
        });
    }

    /// Plays a centered sound with no origin, which replaces nothing.
    /// Source: `S_StartSound` with a NULL origin.
    pub(crate) fn emit_centered_sound(
        &mut self,
        sound: redlink_definitions::SoundEffect,
    ) {
        self.emit_sound(SoundEvent {
            effect: sound,
            origin: SoundOrigin::Anonymous,
            position: None,
        });
    }

    pub(crate) fn sector_sound_position(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<MapPoint> {
        self.sector_box(sector).map(SectorBox::center)
    }

    /// Plays a sound at `position` with no origin.
    pub(crate) fn emit_world_sound(
        &mut self,
        effect: redlink_definitions::SoundEffect,
        position: MapPoint,
    ) {
        self.emit_positioned_sound(SoundOrigin::Anonymous, effect, position);
    }

    /// Plays a sound at `position` from `origin`.
    pub(crate) fn emit_positioned_sound(
        &mut self,
        origin: SoundOrigin,
        effect: redlink_definitions::SoundEffect,
        position: MapPoint,
    ) {
        self.emit_sound(SoundEvent {
            effect,
            origin,
            position: Some(position),
        });
    }

    /// Plays a sound at the sound position of `sector`, from that sector.
    pub(crate) fn emit_sector_sound(
        &mut self,
        sector: RuntimeSectorId,
        effect: redlink_definitions::SoundEffect,
    ) {
        if let Some(position) = self.sector_sound_position(sector) {
            self.emit_positioned_sound(
                SoundOrigin::Sector(sector),
                effect,
                position,
            );
        }
    }

    /// Queues `event`, or drops it when the queue is full.
    pub(crate) fn emit_sound(&mut self, event: SoundEvent) {
        if let Some(slot) =
            self.events.sounds.iter_mut().find(|slot| slot.is_none())
        {
            *slot = Some(event);
        }
    }
}

/// The thing a sound comes from. A later sound from the same origin
/// replaces the earlier one while it still plays.
///
/// Source: `S_StartSound`, which stops the sound of the same origin before
/// it starts a new one. A NULL origin never replaces anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundOrigin {
    /// An actor: its next sound replaces this one.
    Actor(ActorId),
    /// A sector, as moving floors, ceilings, doors and lifts are.
    Sector(RuntimeSectorId),
    /// The player.
    Player,
    /// No origin: the sound replaces nothing and nothing replaces it.
    Anonymous,
}

/// A gameplay sound queued for presentation.
#[derive(Clone, Copy, Debug)]
pub struct SoundEvent {
    /// Effect to resolve against the mounted game data.
    pub effect: redlink_definitions::SoundEffect,
    /// Which thing the sound comes from, for replacement by later sounds.
    pub origin: SoundOrigin,
    /// Source position at emission, or no position for a centered sound.
    pub position: Option<MapPoint>,
}
