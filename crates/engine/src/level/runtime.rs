//! Engine-owned gameplay topology converted from a decoded map.

use crate::compat::CompatibilityProfile;
use crate::specials::{
    KeyColor, KeyItem, LineSpecial, SectorSpecial, decode_line_special,
    decode_sector_special,
};
use crate::things::{DoomThingKind, doom_thing_appearance};
use redlink_resources::{
    DecodedMap, LumpName, MapNode, MapNodeChild, WallTextureCatalog,
    resolve_base_subsector_sector,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;
use thiserror::Error;

type LineGrid = BTreeMap<(i32, i32), Vec<usize>>;
type ThingGrid = BTreeMap<(i32, i32), Vec<usize>>;
const MAX_GRID_CELLS_PER_LINE: i64 = 4_096;
const TWO_SIDED: u32 = 0x0004;
const PLAYER_ONE_START: u16 = 1;
const TELEPORT_DESTINATION: u16 = 14;
const DOOM_THING_SKILL_FLAGS: u32 = 0x0007;
#[cfg(test)]
type TestLine = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);

/// A horizontal position in Doom map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPoint {
    pub x: f64,
    pub y: f64,
}

/// An index into [`RuntimeLevel`]'s mutable sector state.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RuntimeSectorId(usize);

impl RuntimeSectorId {
    /// Sector index in decoded map order.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A stable index for a thing in decoded map order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RuntimeThingId(usize);

impl RuntimeThingId {
    /// Thing index in decoded map order.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A generation-checked identity for one dynamic actor in a [`RuntimeLevel`].
///
/// Unlike [`RuntimeThingId`], this identity does not encode map order and is
/// invalidated when its actor is removed. Reused arena slots receive a new
/// generation, so stale handles cannot target a later actor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ActorId {
    slot: usize,
    generation: u32,
}

impl ActorId {
    /// Arena slot for diagnostics and stable ordering within one generation.
    #[must_use]
    pub const fn index(self) -> usize {
        self.slot
    }
}

/// Initial collision body for a dynamic actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeActorSpawn {
    pub position: MapPoint,
    pub feet_z: f64,
    pub radius: f64,
    pub height: f64,
    /// Hit points. Zero-health actors spawn dead and do not block movement.
    pub health: u16,
    /// Whether this actor blocks other occupants.
    pub solid: bool,
}

/// Engine-owned dynamic actor collision body and lifecycle identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeActor {
    id: ActorId,
    position: MapPoint,
    feet_z: f64,
    radius: f64,
    height: f64,
    health: u16,
    solid: bool,
    grounded: bool,
}

impl RuntimeActor {
    /// Stable identity until this actor is removed.
    #[must_use]
    pub const fn id(&self) -> ActorId {
        self.id
    }

    /// Horizontal map position.
    #[must_use]
    pub const fn position(&self) -> MapPoint {
        self.position
    }

    /// Feet height in map units.
    #[must_use]
    pub const fn feet_z(&self) -> f64 {
        self.feet_z
    }

    /// Collision radius in map units.
    #[must_use]
    pub const fn radius(&self) -> f64 {
        self.radius
    }

    /// Collision height in map units.
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// Whether this actor blocks other occupants.
    #[must_use]
    pub const fn is_solid(&self) -> bool {
        self.solid && self.health > 0
    }

    /// Current hit points; zero means this actor is dead.
    #[must_use]
    pub const fn health(&self) -> u16 {
        self.health
    }

    /// Whether this actor is alive.
    #[must_use]
    pub const fn is_alive(&self) -> bool {
        self.health > 0
    }

    /// Whether this actor stands on its current floor plane.
    #[must_use]
    pub const fn grounded(&self) -> bool {
        self.grounded
    }
}

/// Why a dynamic actor could not be added to a runtime level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum ActorSpawnError {
    #[error("actor position or collision bounds are not finite and positive")]
    InvalidBounds,
    #[error("actor position is outside the runtime map")]
    OutsideLevel,
    #[error("actor arena has no representable slot")]
    TooManyActors,
}

#[derive(Clone, Debug, Default)]
struct ActorArena {
    slots: Vec<ActorSlot>,
    free: Vec<usize>,
}

#[derive(Clone, Debug)]
struct ActorSlot {
    generation: u32,
    actor: Option<RuntimeActor>,
}

impl ActorArena {
    fn spawn(
        &mut self,
        spawn: RuntimeActorSpawn,
        grounded: bool,
    ) -> Result<ActorId, ActorSpawnError> {
        let slot_index = if let Some(index) = self.free.pop() {
            index
        } else {
            let index = self.slots.len();
            if index == usize::MAX {
                return Err(ActorSpawnError::TooManyActors);
            }
            self.slots.push(ActorSlot { generation: 0, actor: None });
            index
        };
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or(ActorSpawnError::TooManyActors)?;
        let id = ActorId { slot: slot_index, generation: slot.generation };
        slot.actor = Some(RuntimeActor {
            id,
            position: spawn.position,
            feet_z: spawn.feet_z,
            radius: spawn.radius,
            height: spawn.height,
            health: spawn.health,
            solid: spawn.solid,
            grounded,
        });
        Ok(id)
    }

    fn remove(&mut self, id: ActorId) -> Option<RuntimeActor> {
        let slot = self.slots.get_mut(id.slot)?;
        if slot.generation != id.generation {
            return None;
        }
        let actor = slot.actor.take()?;
        if let Some(generation) = slot.generation.checked_add(1) {
            slot.generation = generation;
            self.free.push(id.slot);
        }
        Some(actor)
    }

    fn get(&self, id: ActorId) -> Option<&RuntimeActor> {
        let slot = self.slots.get(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_ref()?)
    }

    fn get_mut(&mut self, id: ActorId) -> Option<&mut RuntimeActor> {
        let slot = self.slots.get_mut(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_mut()?)
    }

    fn iter(&self) -> impl Iterator<Item = &RuntimeActor> {
        self.slots.iter().filter_map(|slot| slot.actor.as_ref())
    }
}

/// Classic Doom skill selection used to filter map things.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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
    pub id: RuntimeThingId,
    pub position: MapPoint,
    /// Height above the containing floor supplied by the map format.
    pub height: f64,
    /// Doom editor angle in degrees.
    pub angle_degrees: u16,
    /// Doom editor number identifying the thing type.
    pub type_id: u16,
    /// Normalized Doom/Boom-MBF spawn flags.
    /// TODO: Apply multiplayer and game-mode inclusion flags when those
    /// launch contexts are supported; `thing_spawned` currently filters skill.
    pub flags: u32,
    pub sector: RuntimeSectorId,
}

/// Mutable state for one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSector {
    pub floor_height: f64,
    /// Flat currently painted on the sector floor.
    pub floor_flat: Option<LumpName>,
    pub(crate) lower_texture_height: Option<u16>,
    pub ceiling_height: f64,
    /// Light level; classic shading uses `0..=255` and clamps the rest.
    pub light_level: i32,
    /// Special translated under the level's compatibility profile.
    pub special: SectorSpecial,
    /// Tag that tagged line actions select this sector by.
    pub tag: i32,
}

impl RuntimeSector {
    /// A fully lit sector with the given heights and no special or tag.
    #[must_use]
    pub const fn new(floor_height: f64, ceiling_height: f64) -> Self {
        Self {
            floor_height,
            floor_flat: None,
            lower_texture_height: None,
            ceiling_height,
            light_level: 255,
            special: SectorSpecial::NONE,
            tag: 0,
        }
    }
}

/// A collision-relevant map boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeLine {
    pub start: MapPoint,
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
}

impl RuntimeLine {
    pub(crate) const fn has_two_sided_flag(&self) -> bool {
        self.flags & TWO_SIDED != 0
    }

    /// Whether no opening can exist because the line has only one side.
    #[must_use]
    pub const fn is_one_sided(&self) -> bool {
        self.front.is_none() || self.back.is_none()
    }
}

/// Initial placement for the player-one map thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStart {
    pub position: MapPoint,
    /// Height above the containing floor supplied by the map format.
    pub height: f64,
    /// Doom editor angle in degrees.
    pub angle_degrees: u16,
    pub sector: RuntimeSectorId,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TeleportDestination {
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

impl KeyPickup {
    fn kind(type_id: u16) -> Option<(KeyColor, KeyItem)> {
        Some(match type_id {
            5 => (KeyColor::Blue, KeyItem::Card),
            6 => (KeyColor::Yellow, KeyItem::Card),
            13 => (KeyColor::Red, KeyItem::Card),
            38 => (KeyColor::Red, KeyItem::Skull),
            39 => (KeyColor::Yellow, KeyItem::Skull),
            40 => (KeyColor::Blue, KeyItem::Skull),
            _ => return None,
        })
    }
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
#[derive(Clone, Debug)]
pub struct RuntimeLevel {
    lines: Vec<RuntimeLine>,
    initial_lines: Vec<RuntimeLine>,
    line_grid: LineGrid,
    overflow_lines: Vec<usize>,
    thing_grid: ThingGrid,
    overflow_blocking_things: Vec<usize>,
    sectors: Vec<RuntimeSector>,
    initial_sectors: Vec<RuntimeSector>,
    subsector_sectors: Vec<RuntimeSectorId>,
    /// Linedef of every seg in seg order; `None` for a seg without one.
    seg_lines: Vec<Option<usize>>,
    /// Seg range of every subsector.
    subsector_segs: Vec<Range<usize>>,
    nodes: Vec<RuntimeNode>,
    player_one_start: PlayerStart,
    things: Vec<RuntimeThing>,
    actors: ActorArena,
    skill: SkillLevel,
    thing_collision_enabled: bool,
    collected_things: BTreeSet<RuntimeThingId>,
    thing_pickup_revision: u64,
    /// Full parser-owned map snapshot, including original map-lump bytes, so
    /// engine adapters can expose format-specific fields incrementally.
    source_map: Option<Arc<DecodedMap>>,
    teleport_destinations: BTreeMap<RuntimeSectorId, TeleportDestination>,
    pub(crate) keys: Vec<KeyPickup>,
    initial_keys: Vec<KeyPickup>,
    profile: CompatibilityProfile,
}

/// Failure while converting validated resource data into gameplay topology.
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeMapError {
    #[error("map {map} uses unsupported map encoding {format:?}")]
    UnsupportedMapFormat { map: String, format: redlink_resources::MapFormat },
    #[error("map {map} has unsupported action game family {game:?}")]
    UnsupportedActionGame { map: String, game: crate::compat::GameFamily },
    #[error(
        "map {map} selects unsupported compatibility standard {standard:?} (no action parameters configured)"
    )]
    UnsupportedCompatibilityStandard {
        map: String,
        standard: crate::compat::CompatibilityStandard,
    },
    #[error("map has no player-one start")]
    MissingPlayerStart,
    #[error("linedef {line} references missing {role} vertex {vertex}")]
    MissingLineVertex { line: usize, role: &'static str, vertex: usize },
    #[error("linedef {line} has a zero-length boundary")]
    ZeroLengthLine { line: usize },
    #[error("linedef {line} references missing {side} sidedef {sidedef}")]
    MissingSidedef { line: usize, side: &'static str, sidedef: usize },
    #[error("sidedef {sidedef} references missing sector {sector}")]
    MissingSector { sidedef: usize, sector: usize },
    #[error("subsector {subsector} has no segs")]
    EmptySubsector { subsector: usize },
    #[error("subsector {subsector} references missing seg {seg}")]
    MissingSubsectorSeg { subsector: usize, seg: usize },
    #[error("subsector {subsector} cannot resolve a sector from seg {seg}")]
    MissingSubsectorSector { subsector: usize, seg: usize },
    #[error("BSP node {node} references missing {kind} {index}")]
    MissingBspChild { node: usize, kind: &'static str, index: usize },
    #[error("BSP node {node} has a zero-length partition")]
    ZeroLengthBspPartition { node: usize },
    #[error("BSP graph contains a cycle through node {node}")]
    BspCycle { node: usize },
    #[error("map has {subsectors} subsectors but no BSP root")]
    MissingBspRoot { subsectors: usize },
    #[error("thing {thing} has invalid coordinates or cannot be located")]
    InvalidThing { thing: usize },
}

/// Failure while locating a point in runtime topology.
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeLookupError {
    #[error("cannot locate a non-finite map point")]
    NonFinitePoint,
    #[error("BSP traversal reached an invalid child")]
    InvalidBspTraversal,
}

impl RuntimeLevel {
    #[cfg(test)]
    pub(crate) fn test_level(
        sector_bounds: &[(f64, f64)],
        lines: &[TestLine],
        start: MapPoint,
    ) -> Self {
        let sectors: Vec<_> = sector_bounds
            .iter()
            .map(|&(floor_height, ceiling_height)| {
                RuntimeSector::new(floor_height, ceiling_height)
            })
            .collect();
        let lines: Vec<_> = lines
            .iter()
            .map(|&(start, end, front, back, flags)| RuntimeLine {
                start,
                end,
                front: front.map(RuntimeSectorId),
                back: back.map(RuntimeSectorId),
                flags,
                special: LineSpecial::NONE,
                tag: 0,
            })
            .collect();
        let (line_grid, overflow_lines) = build_line_grid(&lines);
        Self {
            initial_lines: lines.clone(),
            lines,
            line_grid,
            overflow_lines,
            thing_grid: ThingGrid::new(),
            overflow_blocking_things: Vec::new(),
            initial_sectors: sectors.clone(),
            sectors,
            subsector_sectors: vec![RuntimeSectorId(0)],
            seg_lines: Vec::new(),
            subsector_segs: Vec::new(),
            nodes: Vec::new(),
            player_one_start: PlayerStart {
                position: start,
                height: 0.0,
                angle_degrees: 0,
                sector: RuntimeSectorId(0),
            },
            things: Vec::new(),
            actors: ActorArena::default(),
            skill: SkillLevel::default(),
            thing_collision_enabled: true,
            collected_things: BTreeSet::new(),
            thing_pickup_revision: 0,
            source_map: None,
            teleport_destinations: BTreeMap::new(),
            keys: Vec::new(),
            initial_keys: Vec::new(),
            profile: CompatibilityProfile::DEFAULT,
        }
    }

    #[cfg(test)]
    pub(crate) fn add_test_thing(
        &mut self,
        position: MapPoint,
        height: f64,
        type_id: u16,
        sector_index: usize,
    ) -> RuntimeThingId {
        let id = RuntimeThingId(self.things.len());
        self.things.push(RuntimeThing {
            id,
            position,
            height,
            angle_degrees: 0,
            type_id,
            flags: 0,
            sector: RuntimeSectorId(sector_index),
        });
        let (grid, overflow) =
            build_thing_grid(&self.things, redlink_resources::MapFormat::Doom);
        self.thing_grid = grid;
        self.overflow_blocking_things = overflow;
        id
    }
    /// Builds a test level whose point lookup follows explicit BSP nodes.
    ///
    /// Each node is `(origin, direction, right, left)`; the root is last,
    /// as in classic maps. `subsector_sectors` maps each leaf to a sector.
    #[cfg(test)]
    pub(crate) fn test_level_with_bsp(
        sector_bounds: &[(f64, f64)],
        lines: &[TestLine],
        nodes: &[(MapPoint, MapPoint, MapNodeChild, MapNodeChild)],
        subsector_sectors: &[usize],
        start: MapPoint,
    ) -> Self {
        let mut level = Self::test_level(sector_bounds, lines, start);
        level.nodes = nodes
            .iter()
            .map(|&(origin, direction, right, left)| RuntimeNode {
                origin,
                direction,
                right,
                left,
            })
            .collect();
        level.subsector_sectors =
            subsector_sectors.iter().copied().map(RuntimeSectorId).collect();
        let sector = level.point_sector(start).unwrap();
        level.player_one_start.sector = sector;
        level
    }

    /// Sets a test sector's light level and Doom-format special.
    #[cfg(test)]
    pub(crate) fn set_test_sector_light(
        &mut self,
        sector: usize,
        light_level: i32,
        special: i32,
    ) {
        self.sectors[sector].light_level = light_level;
        self.sectors[sector].special = decode_sector_special(
            special,
            redlink_resources::MapFormat::Doom,
            self.profile,
        );
    }

    /// Assigns each test subsector the lines of its segs.
    #[cfg(test)]
    pub(crate) fn set_test_subsector_lines(&mut self, subsectors: &[&[usize]]) {
        self.seg_lines.clear();
        self.subsector_segs.clear();
        for lines in subsectors {
            let first = self.seg_lines.len();
            self.seg_lines.extend(lines.iter().copied().map(Some));
            self.subsector_segs.push(first..self.seg_lines.len());
        }
    }

    /// Sets a test sector's tag.
    #[cfg(test)]
    pub(crate) fn set_test_sector_tag(&mut self, sector: usize, tag: i32) {
        self.sectors[sector].tag = tag;
    }

    /// Replaces the profile and retranslates every line special.
    #[cfg(test)]
    pub(crate) fn set_test_profile(&mut self, profile: CompatibilityProfile) {
        self.profile = profile;
        for line in &mut self.lines {
            line.special = decode_line_special(
                line.special.raw,
                redlink_resources::MapFormat::Doom,
                profile,
            );
        }
    }

    /// Assigns a Doom-format special, translated under the level's
    /// profile, to a test line.
    #[cfg(test)]
    pub(crate) fn set_test_line_special(&mut self, line: usize, special: i32) {
        self.lines[line].special = decode_line_special(
            special,
            redlink_resources::MapFormat::Doom,
            self.profile,
        );
    }

    /// Sets a test line's tag.
    #[cfg(test)]
    pub(crate) fn set_test_line_tag(&mut self, line: usize, tag: i32) {
        self.lines[line].tag = tag;
    }

    /// Converts resource-owned decoded map records into gameplay state,
    /// interpreting specials under `profile`.
    pub fn from_decoded(
        source_map: Arc<DecodedMap>,
        profile: CompatibilityProfile,
        textures: &WallTextureCatalog,
    ) -> Result<Self, RuntimeMapError> {
        let map = source_map.as_ref();
        let format = map.format();
        if format != redlink_resources::MapFormat::Doom {
            return Err(RuntimeMapError::UnsupportedMapFormat {
                map: map.name().to_owned(),
                format,
            });
        }
        if profile.game != crate::compat::GameFamily::Doom {
            return Err(RuntimeMapError::UnsupportedActionGame {
                map: map.name().to_owned(),
                game: profile.game,
            });
        }
        if !profile.level.has_parameters() {
            return Err(RuntimeMapError::UnsupportedCompatibilityStandard {
                map: map.name().to_owned(),
                standard: profile.level.standard(),
            });
        }
        let vertices: Vec<_> = map.vertices().collect();
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let map_lines: Vec<_> = map.linedefs().collect();
        let mut sectors: Vec<_> = map
            .sectors()
            .map(|sector| RuntimeSector {
                floor_height: f64::from(sector.floor_height),
                floor_flat: sector.floor_flat,
                lower_texture_height: None,
                ceiling_height: f64::from(sector.ceiling_height),
                light_level: sector.light_level,
                special: decode_sector_special(sector.special, format, profile),
                tag: sector.tag,
            })
            .collect();
        let mut lines = Vec::with_capacity(map.linedef_count());
        for (line_index, line) in map_lines.iter().copied().enumerate() {
            let start = vertices.get(line.start).ok_or(
                RuntimeMapError::MissingLineVertex {
                    line: line_index,
                    role: "start",
                    vertex: line.start,
                },
            )?;
            let end = vertices.get(line.end).ok_or(
                RuntimeMapError::MissingLineVertex {
                    line: line_index,
                    role: "end",
                    vertex: line.end,
                },
            )?;
            if start.x == end.x && start.y == end.y {
                return Err(RuntimeMapError::ZeroLengthLine {
                    line: line_index,
                });
            }
            let front = sector_for_side(
                line_index,
                "front",
                line.front,
                &sidedefs,
                sectors.len(),
            )?;
            let back = sector_for_side(
                line_index,
                "back",
                line.back,
                &sidedefs,
                sectors.len(),
            )?;
            if line.flags & TWO_SIDED != 0
                && let (Some(front), Some(back)) = (front, back)
            {
                let height = [line.front, line.back]
                    .into_iter()
                    .flatten()
                    .filter_map(|side| sidedefs.get(side))
                    .filter_map(|side| match side.lower {
                        Some(name) => textures.height(name),
                        None => textures.first_height(),
                    })
                    .min();
                if let Some(height) = height {
                    for id in [front, back] {
                        if let Some(sector) = sectors.get_mut(id.index()) {
                            sector.lower_texture_height = Some(
                                sector
                                    .lower_texture_height
                                    .map_or(height, |previous| {
                                        previous.min(height)
                                    }),
                            );
                        }
                    }
                }
            }
            lines.push(RuntimeLine {
                start: MapPoint { x: start.x, y: start.y },
                end: MapPoint { x: end.x, y: end.y },
                front,
                back,
                flags: line.flags,
                special: decode_line_special(line.special, format, profile),
                tag: line.tag,
            });
        }

        let segs: Vec<_> = map.segs().collect();
        let subsectors: Vec<_> = map.subsectors().collect();
        let mut subsector_sectors = Vec::with_capacity(subsectors.len());
        let mut subsector_segs = Vec::with_capacity(subsectors.len());
        for (subsector_index, subsector) in subsectors.iter().enumerate() {
            if subsector.seg_count == 0 {
                return Err(RuntimeMapError::EmptySubsector {
                    subsector: subsector_index,
                });
            }
            let end = subsector
                .first_seg
                .checked_add(subsector.seg_count)
                .ok_or(RuntimeMapError::MissingSubsectorSeg {
                    subsector: subsector_index,
                    seg: subsector.first_seg,
                })?;
            let Some(run) = segs.get(subsector.first_seg..end) else {
                let seg = if subsector.first_seg < segs.len() {
                    segs.len()
                } else {
                    subsector.first_seg
                };
                return Err(RuntimeMapError::MissingSubsectorSeg {
                    subsector: subsector_index,
                    seg,
                });
            };
            let sector =
                resolve_base_subsector_sector(run, &map_lines, &sidedefs)
                    .map(|(sector, _)| RuntimeSectorId(sector))
                    .ok_or(RuntimeMapError::MissingSubsectorSector {
                        subsector: subsector_index,
                        seg: subsector.first_seg,
                    })?;
            subsector_sectors.push(sector);
            subsector_segs.push(subsector.first_seg..end);
        }
        let seg_lines = segs.iter().map(|seg| seg.linedef).collect();

        let nodes: Vec<_> = map.nodes().map(runtime_node).collect();
        validate_bsp(&nodes, subsector_sectors.len())?;
        let mut things = Vec::with_capacity(map.thing_count());
        for (index, thing) in map.things().enumerate() {
            let position = MapPoint { x: thing.x, y: thing.y };
            if !thing.x.is_finite()
                || !thing.y.is_finite()
                || !thing.height.is_finite()
            {
                return Err(RuntimeMapError::InvalidThing { thing: index });
            }
            let subsector =
                point_subsector(&nodes, subsector_sectors.len(), position)
                    .map_err(|_| RuntimeMapError::InvalidThing {
                        thing: index,
                    })?;
            let sector = *subsector_sectors
                .get(subsector)
                .ok_or(RuntimeMapError::InvalidThing { thing: index })?;
            things.push(RuntimeThing {
                id: RuntimeThingId(index),
                position,
                height: thing.height,
                angle_degrees: thing.angle,
                type_id: thing.type_id,
                flags: thing.flags,
                sector,
            });
        }
        let start = things
            .iter()
            .rev()
            .find(|thing| thing.type_id == PLAYER_ONE_START)
            .ok_or(RuntimeMapError::MissingPlayerStart)?;
        let start = PlayerStart {
            position: start.position,
            height: start.height,
            angle_degrees: start.angle_degrees,
            sector: start.sector,
        };
        let mut teleport_destinations = BTreeMap::new();
        let mut keys = Vec::new();
        if format == redlink_resources::MapFormat::Doom {
            for thing in &things {
                let key = KeyPickup::kind(thing.type_id);
                if key.is_none() && thing.type_id != TELEPORT_DESTINATION {
                    continue;
                }
                if let Some((color, item)) = key {
                    keys.push(KeyPickup {
                        id: thing.id,
                        position: thing.position,
                        sector: thing.sector,
                        color,
                        item,
                    });
                } else {
                    teleport_destinations.entry(thing.sector).or_insert(
                        TeleportDestination {
                            position: thing.position,
                            angle_degrees: thing.angle_degrees,
                        },
                    );
                }
            }
        }

        let (line_grid, overflow_lines) = build_line_grid(&lines);
        let (thing_grid, overflow_blocking_things) =
            build_thing_grid(&things, format);
        Ok(Self {
            initial_lines: lines.clone(),
            lines,
            line_grid,
            overflow_lines,
            thing_grid,
            overflow_blocking_things,
            initial_sectors: sectors.clone(),
            sectors,
            subsector_sectors,
            seg_lines,
            subsector_segs,
            nodes,
            player_one_start: PlayerStart {
                position: start.position,
                height: start.height,
                angle_degrees: start.angle_degrees,
                sector: start.sector,
            },
            things,
            actors: ActorArena::default(),
            skill: SkillLevel::default(),
            thing_collision_enabled: format
                == redlink_resources::MapFormat::Doom,
            collected_things: BTreeSet::new(),
            thing_pickup_revision: 0,
            source_map: Some(source_map),
            teleport_destinations,
            initial_keys: keys.clone(),
            keys,
            profile,
        })
    }

    /// Rules this level's specials were translated under.
    #[must_use]
    pub const fn profile(&self) -> CompatibilityProfile {
        self.profile
    }

    pub fn lines(&self) -> impl ExactSizeIterator<Item = &RuntimeLine> {
        self.lines.iter()
    }

    /// Iterates all map things in decoded map order.
    pub fn things(&self) -> impl ExactSizeIterator<Item = &RuntimeThing> {
        self.things.iter()
    }

    /// Skill used by gameplay rules to filter classic Doom map things.
    #[must_use]
    pub const fn skill(&self) -> SkillLevel {
        self.skill
    }

    /// Starts a fresh level attempt at `skill`, restoring every map thing.
    pub fn start_new_game(&mut self, skill: SkillLevel) {
        self.skill = skill;
        self.lines.clone_from(&self.initial_lines);
        self.sectors.clone_from(&self.initial_sectors);
        self.keys.clone_from(&self.initial_keys);
        let actors: Vec<_> = self.actors.iter().map(|actor| actor.id).collect();
        for actor in actors {
            self.actors.remove(actor);
        }
        self.collected_things.clear();
        self.thing_pickup_revision = self.thing_pickup_revision.wrapping_add(1);
    }

    /// Whether this map thing is eligible for the selected Doom skill.
    #[must_use]
    pub fn thing_spawned(&self, id: RuntimeThingId) -> bool {
        let Some(thing) = self.thing(id) else { return false };
        let is_classic_doom = self.source_map.as_deref().is_some_and(|map| {
            map.format() == redlink_resources::MapFormat::Doom
        });
        !is_classic_doom
            || thing.flags & DOOM_THING_SKILL_FLAGS & self.skill.spawn_flag()
                != 0
    }

    /// The complete decoded source map retained for this level's lifetime.
    #[must_use]
    pub fn source_map(&self) -> Option<&DecodedMap> {
        self.source_map.as_deref()
    }

    /// Spawns a dynamic collision body and assigns a generation-checked ID.
    ///
    /// Dynamic actors are separate from immutable map things. The spawn
    /// position must resolve to a map sector; callers may then use the actor
    /// query APIs for movement, mover clearance and combat traces.
    pub fn spawn_actor(
        &mut self,
        spawn: RuntimeActorSpawn,
    ) -> Result<ActorId, ActorSpawnError> {
        if !spawn.position.x.is_finite()
            || !spawn.position.y.is_finite()
            || !spawn.feet_z.is_finite()
            || !spawn.radius.is_finite()
            || spawn.radius <= 0.0
            || !spawn.height.is_finite()
            || spawn.height <= 0.0
        {
            return Err(ActorSpawnError::InvalidBounds);
        }
        let sector = self
            .point_sector(spawn.position)
            .ok()
            .and_then(|id| self.sector(id))
            .ok_or(ActorSpawnError::OutsideLevel)?;
        let grounded = spawn.feet_z == sector.floor_height;
        self.actors.spawn(spawn, grounded)
    }

    /// Removes an actor. A later actor may reuse its slot with a new
    /// generation; the removed identity will remain invalid.
    pub fn remove_actor(&mut self, id: ActorId) -> Option<RuntimeActor> {
        self.actors.remove(id)
    }

    /// Returns the actor matching `id`, or `None` for a stale identity.
    #[must_use]
    pub fn actor(&self, id: ActorId) -> Option<&RuntimeActor> {
        self.actors.get(id)
    }

    /// Applies hit-point damage to an actor. Returns the health actually lost;
    /// dead actors retain identity but no longer block collision or movers.
    pub fn damage_actor(&mut self, id: ActorId, amount: u16) -> Option<u16> {
        let actor = self.actors.get_mut(id)?;
        let previous = actor.health;
        actor.health = previous.saturating_sub(amount);
        Some(previous - actor.health)
    }

    /// Iterates live dynamic actors in arena order.
    pub fn actors(&self) -> impl Iterator<Item = &RuntimeActor> {
        self.actors.iter()
    }

    /// Updates an actor's map position and feet height if the destination is
    /// finite and belongs to a map sector. Collision resolution is performed
    /// by the position-query and movement operations, not this storage setter.
    pub fn set_actor_pose(
        &mut self,
        id: ActorId,
        position: MapPoint,
        feet_z: f64,
    ) -> bool {
        if !position.x.is_finite()
            || !position.y.is_finite()
            || !feet_z.is_finite()
        {
            return false;
        }
        let Some(sector_id) = self.point_sector(position).ok() else {
            return false;
        };
        let Some(sector) = self.sector(sector_id) else { return false };
        let grounded = feet_z == sector.floor_height;
        let Some(actor) = self.actors.get_mut(id) else { return false };
        actor.position = position;
        actor.feet_z = feet_z;
        actor.grounded = grounded;
        true
    }

    /// Returns a map thing by its stable decoded-order identity.
    #[must_use]
    pub fn thing(&self, id: RuntimeThingId) -> Option<&RuntimeThing> {
        self.things.get(id.0)
    }

    /// Whether a nonrepeatable map Thing has been collected from this level.
    #[must_use]
    pub fn thing_collected(&self, id: RuntimeThingId) -> bool {
        self.collected_things.contains(&id)
    }

    /// Changes only when a map Thing is collected; render adapters can avoid
    /// rebuilding static sprite instances on ordinary frames.
    #[must_use]
    pub const fn thing_pickup_revision(&self) -> u64 {
        self.thing_pickup_revision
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

    /// Returns one linedef by its stable index in [`Self::lines`] order.
    /// Returns the live floor flat by decoded sector index.
    #[must_use]
    pub fn floor_flat(&self, index: usize) -> Option<LumpName> {
        self.sectors.get(index)?.floor_flat
    }

    #[must_use]
    pub fn line(&self, index: usize) -> Option<&RuntimeLine> {
        self.lines.get(index)
    }

    /// Returns indices of linedef candidates overlapping an axis-aligned
    /// query box. Results are deduplicated and in ascending linedef order.
    pub(crate) fn line_candidates(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> Vec<usize> {
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            return (0..self.lines.len()).collect();
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            return (0..self.lines.len()).collect();
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            return (0..self.lines.len()).collect();
        }
        let mut found = self.overflow_lines.clone();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(indices) = self.line_grid.get(&(x, y)) {
                    found.extend_from_slice(indices);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Returns nearby blocking map Things in stable map order.
    pub(crate) fn thing_candidates(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> Vec<&RuntimeThing> {
        if !self.thing_collision_enabled {
            return Vec::new();
        }
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        }
        let mut found = self.overflow_blocking_things.clone();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(indices) = self.thing_grid.get(&(x, y)) {
                    found.extend_from_slice(indices);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .filter_map(|index| self.things.get(index))
            .filter(|thing| self.thing_spawned(thing.id))
            .collect()
    }

    /// Removes a line's action special, as one-shot activations do.
    pub(crate) fn clear_line_special(&mut self, index: usize) {
        if let Some(line) = self.lines.get_mut(index) {
            line.special = LineSpecial::NONE;
        }
    }

    /// Sectors a tagged action on a line with `tag` selects, in sector
    /// order, following the profile's zero-tag rule.
    pub fn tagged_sectors(
        &self,
        tag: i32,
    ) -> impl Iterator<Item = RuntimeSectorId> + '_ {
        let selects =
            tag != 0 || self.profile.zero_tag_selects_untagged_sectors();
        self.sectors
            .iter()
            .enumerate()
            .filter(move |(_, sector)| selects && sector.tag == tag)
            .map(|(index, _)| RuntimeSectorId(index))
    }

    pub(crate) fn teleport_destination(
        &self,
        tag: i32,
    ) -> Option<TeleportDestination> {
        self.tagged_sectors(tag)
            .find_map(|sector| self.teleport_destinations.get(&sector).copied())
    }

    #[cfg(test)]
    pub(crate) fn set_test_teleport_destination(
        &mut self,
        position: MapPoint,
        angle_degrees: u16,
    ) {
        let sector = self.point_sector(position).unwrap();
        self.teleport_destinations
            .entry(sector)
            .or_insert(TeleportDestination { position, angle_degrees });
    }

    #[cfg(test)]
    pub(crate) fn set_test_key(&mut self, position: MapPoint, type_id: u16) {
        let sector = self.point_sector(position).unwrap();
        let (color, item) = KeyPickup::kind(type_id).unwrap();
        let id = RuntimeThingId(self.things.len());
        self.things.push(RuntimeThing {
            id,
            position,
            height: 0.0,
            angle_degrees: 0,
            type_id,
            flags: 0,
            sector,
        });
        self.keys.push(KeyPickup { id, position, sector, color, item });
    }

    /// Identifier of the sector at `index` in decoded map order.
    pub(crate) fn sector_id(&self, index: usize) -> Option<RuntimeSectorId> {
        (index < self.sectors.len()).then_some(RuntimeSectorId(index))
    }

    #[must_use]
    pub fn sector(&self, id: RuntimeSectorId) -> Option<&RuntimeSector> {
        self.sectors.get(id.0)
    }

    /// Iterates mutable sector state in sector index order.
    pub fn sectors(&self) -> impl ExactSizeIterator<Item = &RuntimeSector> {
        self.sectors.iter()
    }

    pub(crate) fn sector_mut(
        &mut self,
        id: RuntimeSectorId,
    ) -> Option<&mut RuntimeSector> {
        self.sectors.get_mut(id.0)
    }

    /// Linedefs of a subsector's segs, in seg order; empty for an unknown
    /// subsector.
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

    #[must_use]
    pub const fn player_one_start(&self) -> PlayerStart {
        self.player_one_start
    }

    /// Finds the sector containing a finite horizontal point through the BSP.
    pub fn point_sector(
        &self,
        point: MapPoint,
    ) -> Result<RuntimeSectorId, RuntimeLookupError> {
        let subsector =
            point_subsector(&self.nodes, self.subsector_sectors.len(), point)?;
        self.subsector_sectors
            .get(subsector)
            .copied()
            .ok_or(RuntimeLookupError::InvalidBspTraversal)
    }
}

fn sector_for_side(
    line: usize,
    side: &'static str,
    sidedef: Option<usize>,
    sidedefs: &[redlink_resources::MapSidedef],
    sector_count: usize,
) -> Result<Option<RuntimeSectorId>, RuntimeMapError> {
    let Some(sidedef_index) = sidedef else { return Ok(None) };
    let sidedef =
        sidedefs.get(sidedef_index).ok_or(RuntimeMapError::MissingSidedef {
            line,
            side,
            sidedef: sidedef_index,
        })?;
    if sidedef.sector >= sector_count {
        return Err(RuntimeMapError::MissingSector {
            sidedef: sidedef_index,
            sector: sidedef.sector,
        });
    }
    Ok(Some(RuntimeSectorId(sidedef.sector)))
}

const GRID_CELL_SIZE: f64 = 128.0;

fn cell(value: f64) -> Option<i32> {
    let cell = (value / GRID_CELL_SIZE).floor();
    (cell.is_finite()
        && cell >= f64::from(i32::MIN)
        && cell <= f64::from(i32::MAX))
    .then_some(cell as i32)
}

fn grid_bounds(min: MapPoint, max: MapPoint) -> Option<(i32, i32, i32, i32)> {
    let min_x = cell(min.x.min(max.x))?;
    let max_x = cell(min.x.max(max.x))?;
    let min_y = cell(min.y.min(max.y))?;
    let max_y = cell(min.y.max(max.y))?;
    Some((min_x, max_x, min_y, max_y))
}

fn grid_cell_count(
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> Option<i64> {
    let width =
        i64::from(max_x).checked_sub(i64::from(min_x))?.checked_add(1)?;
    let height =
        i64::from(max_y).checked_sub(i64::from(min_y))?.checked_add(1)?;
    width.checked_mul(height)
}

fn build_line_grid(lines: &[RuntimeLine]) -> (LineGrid, Vec<usize>) {
    let mut grid = BTreeMap::new();
    let mut overflow_lines = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((min_x, max_x, min_y, max_y)) =
            grid_bounds(line.start, line.end)
        else {
            overflow_lines.push(index);
            continue;
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            overflow_lines.push(index);
            continue;
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            overflow_lines.push(index);
            continue;
        }
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                grid.entry((x, y)).or_insert_with(Vec::new).push(index);
            }
        }
    }
    (grid, overflow_lines)
}

fn build_thing_grid(
    things: &[RuntimeThing],
    format: redlink_resources::MapFormat,
) -> (ThingGrid, Vec<usize>) {
    let mut grid = ThingGrid::new();
    let mut overflow = Vec::new();
    if format != redlink_resources::MapFormat::Doom {
        return (grid, overflow);
    }
    for (index, thing) in things.iter().enumerate() {
        let Some(appearance) = doom_thing_appearance(thing.type_id)
            .filter(|_| is_interactive_thing(thing.type_id))
        else {
            continue;
        };
        let radius = if appearance.blocking {
            f64::from(appearance.blocking_radius)
        } else {
            20.0
        };
        let min = MapPoint {
            x: thing.position.x - radius,
            y: thing.position.y - radius,
        };
        let max = MapPoint {
            x: thing.position.x + radius,
            y: thing.position.y + radius,
        };
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            overflow.push(index);
            continue;
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            overflow.push(index);
            continue;
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            overflow.push(index);
            continue;
        }
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                grid.entry((x, y)).or_default().push(index);
            }
        }
    }
    (grid, overflow)
}

fn is_interactive_thing(type_id: u16) -> bool {
    doom_thing_appearance(type_id).is_some_and(|appearance| {
        appearance.blocking || appearance.kind == DoomThingKind::Pickup
    })
}

fn runtime_node(node: MapNode) -> RuntimeNode {
    RuntimeNode {
        origin: MapPoint { x: f64::from(node.x), y: f64::from(node.y) },
        direction: MapPoint { x: f64::from(node.dx), y: f64::from(node.dy) },
        right: node.right,
        left: node.left,
    }
}

fn validate_bsp(
    nodes: &[RuntimeNode],
    subsector_count: usize,
) -> Result<(), RuntimeMapError> {
    if nodes.is_empty() {
        return if subsector_count == 1 {
            Ok(())
        } else {
            Err(RuntimeMapError::MissingBspRoot { subsectors: subsector_count })
        };
    }
    for (index, node) in nodes.iter().enumerate() {
        if node.direction.x == 0.0 && node.direction.y == 0.0 {
            return Err(RuntimeMapError::ZeroLengthBspPartition {
                node: index,
            });
        }
        for child in [node.right, node.left] {
            match child {
                MapNodeChild::Node(child) if child >= nodes.len() => {
                    return Err(RuntimeMapError::MissingBspChild {
                        node: index,
                        kind: "node",
                        index: child,
                    });
                }
                MapNodeChild::Subsector(child) if child >= subsector_count => {
                    return Err(RuntimeMapError::MissingBspChild {
                        node: index,
                        kind: "subsector",
                        index: child,
                    });
                }
                _ => {}
            }
        }
    }
    let mut states = vec![0_u8; nodes.len()];
    let mut stack = vec![(nodes.len() - 1, false)];
    while let Some((index, leaving)) = stack.pop() {
        let state =
            *states.get(index).ok_or(RuntimeMapError::MissingBspChild {
                node: index,
                kind: "node",
                index,
            })?;
        if leaving {
            *states.get_mut(index).ok_or(
                RuntimeMapError::MissingBspChild {
                    node: index,
                    kind: "node",
                    index,
                },
            )? = 2;
            continue;
        }
        match state {
            1 => return Err(RuntimeMapError::BspCycle { node: index }),
            2 => continue,
            _ => {}
        }
        *states.get_mut(index).ok_or(RuntimeMapError::MissingBspChild {
            node: index,
            kind: "node",
            index,
        })? = 1;
        stack.push((index, true));
        let node =
            nodes.get(index).ok_or(RuntimeMapError::MissingBspChild {
                node: index,
                kind: "node",
                index,
            })?;
        for child in [node.right, node.left] {
            if let MapNodeChild::Node(child) = child {
                stack.push((child, false));
            }
        }
    }
    Ok(())
}

fn point_subsector(
    nodes: &[RuntimeNode],
    subsector_count: usize,
    point: MapPoint,
) -> Result<usize, RuntimeLookupError> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(RuntimeLookupError::NonFinitePoint);
    }
    if nodes.is_empty() {
        return (subsector_count == 1)
            .then_some(0)
            .ok_or(RuntimeLookupError::InvalidBspTraversal);
    }
    let mut child = MapNodeChild::Node(nodes.len() - 1);
    for _ in 0..=nodes.len() {
        match child {
            MapNodeChild::Subsector(index) => {
                return (index < subsector_count)
                    .then_some(index)
                    .ok_or(RuntimeLookupError::InvalidBspTraversal);
            }
            MapNodeChild::Node(index) => {
                let node = nodes
                    .get(index)
                    .ok_or(RuntimeLookupError::InvalidBspTraversal)?;
                // Positive is the partition's right-hand (front) side, the
                // same orientation geometry reconstruction clips with. A
                // point exactly on the partition belongs to the back child,
                // as in classic Doom.
                let side = (point.x - node.origin.x) * node.direction.y
                    - (point.y - node.origin.y) * node.direction.x;
                child = if side > 0.0 { node.right } else { node.left };
            }
        }
    }
    Err(RuntimeLookupError::InvalidBspTraversal)
}

#[cfg(test)]
mod tests;
