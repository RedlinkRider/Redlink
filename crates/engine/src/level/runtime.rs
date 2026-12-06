//! Engine-owned gameplay topology converted from a decoded map.

use crate::compat::CompatibilityProfile;
use crate::specials::{
    KeyColor, KeyItem, LineSpecial, SectorSpecial, decode_line_special,
    decode_sector_special,
};
use redlink_resources::{
    DecodedMap, LumpName, MapNodeChild, WallTextureCatalog,
    resolve_base_subsector_sector,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;
use thiserror::Error;

mod actors;
mod spatial;

use spatial::{
    LineGrid, ThingGrid, build_line_grid, build_thing_grid, point_subsector,
    runtime_node, validate_bsp,
};

use actors::ActorArena;
pub use actors::{ActorId, ActorSpawnError, RuntimeActor, RuntimeActorSpawn};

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
        let actors: Vec<_> =
            self.actors.iter().map(|actor| actor.id()).collect();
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

#[cfg(test)]
mod tests;
