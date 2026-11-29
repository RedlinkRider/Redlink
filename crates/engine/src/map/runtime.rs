//! Engine-owned gameplay topology converted from a decoded map.

use crate::rules::{
    CompatibilityProfile, LineSpecial, SectorSpecial, translate_line_special,
    translate_sector_special,
};
use redlink_resources::{DecodedMap, MapNode, MapNodeChild, MapSeg};
use std::collections::BTreeMap;
use std::ops::Range;
use thiserror::Error;

type LineGrid = BTreeMap<(i32, i32), Vec<usize>>;
const MAX_GRID_CELLS_PER_LINE: i64 = 4_096;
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

/// Mutable state for one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSector {
    pub floor_height: f64,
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
    line_grid: LineGrid,
    overflow_lines: Vec<usize>,
    sectors: Vec<RuntimeSector>,
    subsector_sectors: Vec<RuntimeSectorId>,
    /// Linedef of every seg in seg order; `None` for a seg without one.
    seg_lines: Vec<Option<usize>>,
    /// Seg range of every subsector.
    subsector_segs: Vec<Range<usize>>,
    nodes: Vec<RuntimeNode>,
    player_one_start: PlayerStart,
    profile: CompatibilityProfile,
}

/// Failure while converting validated resource data into gameplay topology.
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeMapError {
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
    #[error("player-one start has non-finite coordinates")]
    InvalidPlayerStart,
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
            lines,
            line_grid,
            overflow_lines,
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
            profile: CompatibilityProfile::DEFAULT,
        }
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
        self.sectors[sector].special = translate_sector_special(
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
            line.special = translate_line_special(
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
        self.lines[line].special = translate_line_special(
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
        map: &DecodedMap,
        profile: CompatibilityProfile,
    ) -> Result<Self, RuntimeMapError> {
        let vertices: Vec<_> = map.vertices().collect();
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let format = map.format();
        let sectors: Vec<_> = map
            .sectors()
            .map(|sector| RuntimeSector {
                floor_height: f64::from(sector.floor_height),
                ceiling_height: f64::from(sector.ceiling_height),
                light_level: sector.light_level,
                special: translate_sector_special(
                    sector.special,
                    format,
                    profile,
                ),
                tag: sector.tag,
            })
            .collect();
        let mut lines = Vec::with_capacity(map.linedef_count());
        for (line_index, line) in map.linedefs().enumerate() {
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
            lines.push(RuntimeLine {
                start: MapPoint { x: start.x, y: start.y },
                end: MapPoint { x: end.x, y: end.y },
                front,
                back,
                flags: line.flags,
                special: translate_line_special(line.special, format, profile),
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
            let sector = (0..subsector.seg_count)
                .map(|offset| {
                    let seg_index = subsector
                        .first_seg
                        .checked_add(offset)
                        .ok_or(RuntimeMapError::MissingSubsectorSeg {
                            subsector: subsector_index,
                            seg: subsector.first_seg,
                        })?;
                    let seg = segs.get(seg_index).ok_or(
                        RuntimeMapError::MissingSubsectorSeg {
                            subsector: subsector_index,
                            seg: seg_index,
                        },
                    )?;
                    Ok(sector_for_seg(seg, &lines))
                })
                .find_map(|result: Result<_, RuntimeMapError>| {
                    result.transpose()
                })
                .transpose()?
                .ok_or(RuntimeMapError::MissingSubsectorSector {
                    subsector: subsector_index,
                    seg: subsector.first_seg,
                })?;
            subsector_sectors.push(sector);
            let first = subsector.first_seg.min(segs.len());
            let end = first.saturating_add(subsector.seg_count).min(segs.len());
            subsector_segs.push(first..end);
        }
        let seg_lines = segs.iter().map(|seg| seg.linedef).collect();

        let nodes: Vec<_> = map.nodes().map(runtime_node).collect();
        validate_bsp(&nodes, subsector_sectors.len())?;
        let start = super::player_one_start(map)
            .ok_or(RuntimeMapError::MissingPlayerStart)?;
        if !start.x.is_finite()
            || !start.y.is_finite()
            || !start.height.is_finite()
        {
            return Err(RuntimeMapError::InvalidPlayerStart);
        }
        let start_position = MapPoint { x: start.x, y: start.y };
        let sector =
            point_subsector(&nodes, subsector_sectors.len(), start_position)
                .map_err(|_| RuntimeMapError::InvalidPlayerStart)?;
        let sector = *subsector_sectors
            .get(sector)
            .ok_or(RuntimeMapError::InvalidPlayerStart)?;

        let (line_grid, overflow_lines) = build_line_grid(&lines);
        Ok(Self {
            lines,
            line_grid,
            overflow_lines,
            sectors,
            subsector_sectors,
            seg_lines,
            subsector_segs,
            nodes,
            player_one_start: PlayerStart {
                position: start_position,
                height: start.height,
                angle_degrees: start.angle,
                sector,
            },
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

    /// Returns one linedef by its stable index in [`Self::lines`] order.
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

fn sector_for_seg(
    seg: &MapSeg,
    lines: &[RuntimeLine],
) -> Option<RuntimeSectorId> {
    let line = lines.get(seg.linedef?)?;
    match seg.direction {
        0 => line.front,
        1 => line.back,
        _ => None,
    }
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
mod tests {
    use super::*;

    const PLAYER_RADIUS: f64 = 16.0;
    const BLOCKING_LINE: u32 = 0x0001;

    fn point_segment_distance(
        point: MapPoint,
        start: MapPoint,
        end: MapPoint,
    ) -> f64 {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let length_squared = dx * dx + dy * dy;
        if length_squared == 0.0 {
            return ((point.x - start.x).powi(2) + (point.y - start.y).powi(2))
                .sqrt();
        }
        let amount = (((point.x - start.x) * dx + (point.y - start.y) * dy)
            / length_squared)
            .clamp(0.0, 1.0);
        let nearest_x = start.x + dx * amount;
        let nearest_y = start.y + dy * amount;
        ((point.x - nearest_x).powi(2) + (point.y - nearest_y).powi(2)).sqrt()
    }

    fn collision_oracle<'a>(
        level: &RuntimeLevel,
        point: MapPoint,
        lines: impl Iterator<Item = &'a RuntimeLine>,
    ) -> Option<(f64, f64)> {
        let base = level.sectors.first()?;
        let mut floor = base.floor_height;
        let mut ceiling = base.ceiling_height;
        for line in lines {
            if point_segment_distance(point, line.start, line.end)
                > PLAYER_RADIUS
            {
                continue;
            }
            let (Some(front), Some(back)) = (line.front, line.back) else {
                return None;
            };
            if line.flags & BLOCKING_LINE != 0 {
                return None;
            }
            let (Some(front), Some(back)) =
                (level.sector(front), level.sector(back))
            else {
                return None;
            };
            floor = floor.max(front.floor_height.max(back.floor_height));
            ceiling =
                ceiling.min(front.ceiling_height.min(back.ceiling_height));
        }
        Some((floor, ceiling))
    }

    fn assert_grid_matches_oracle(level: &RuntimeLevel, point: MapPoint) {
        let indexed = collision_oracle(
            level,
            point,
            level
                .line_candidates(
                    MapPoint {
                        x: point.x - PLAYER_RADIUS,
                        y: point.y - PLAYER_RADIUS,
                    },
                    MapPoint {
                        x: point.x + PLAYER_RADIUS,
                        y: point.y + PLAYER_RADIUS,
                    },
                )
                .into_iter()
                .map(|index| level.line(index).unwrap()),
        );
        assert_eq!(
            indexed,
            collision_oracle(level, point, level.lines()),
            "indexed collision candidates diverged from the all-linedef oracle at {point:?}"
        );
    }

    fn level() -> RuntimeLevel {
        let sectors = vec![
            RuntimeSector::new(0.0, 128.0),
            RuntimeSector::new(24.0, 128.0),
        ];
        RuntimeLevel {
            lines: vec![],
            line_grid: BTreeMap::new(),
            overflow_lines: vec![],
            sectors,
            subsector_sectors: vec![RuntimeSectorId(0), RuntimeSectorId(1)],
            seg_lines: vec![],
            subsector_segs: vec![],
            nodes: vec![RuntimeNode {
                origin: MapPoint { x: 0.0, y: 0.0 },
                direction: MapPoint { x: 0.0, y: 1.0 },
                right: MapNodeChild::Subsector(0),
                left: MapNodeChild::Subsector(1),
            }],
            player_one_start: PlayerStart {
                position: MapPoint { x: 1.0, y: 0.0 },
                height: 0.0,
                angle_degrees: 0,
                sector: RuntimeSectorId(0),
            },
            profile: CompatibilityProfile::DEFAULT,
        }
    }

    #[test]
    fn point_lookup_uses_classic_bsp_sides() {
        // The fixture partition points north, so east is its right side.
        let level = level();
        assert_eq!(
            level.point_sector(MapPoint { x: 1.0, y: 5.0 }),
            Ok(RuntimeSectorId(0))
        );
        assert_eq!(
            level.point_sector(MapPoint { x: -1.0, y: 5.0 }),
            Ok(RuntimeSectorId(1))
        );
        // A point on the partition itself resolves to the back child.
        assert_eq!(
            level.point_sector(MapPoint { x: 0.0, y: 5.0 }),
            Ok(RuntimeSectorId(1))
        );
    }

    #[test]
    fn mutable_sector_state_is_independent_of_topology() {
        let mut level = level();
        let sector = level.point_sector(MapPoint { x: 1.0, y: 0.0 }).unwrap();
        level.sector_mut(sector).unwrap().floor_height = 48.0;
        assert_eq!(level.sector(sector).unwrap().floor_height, 48.0);
        assert_eq!(level.point_sector(MapPoint { x: 1.0, y: 0.0 }), Ok(sector));
    }

    #[test]
    fn rejects_non_finite_points() {
        assert_eq!(
            level().point_sector(MapPoint { x: f64::NAN, y: 0.0 }),
            Err(RuntimeLookupError::NonFinitePoint)
        );
    }

    #[test]
    fn detects_cycles_when_validating_bsp() {
        let nodes = [RuntimeNode {
            origin: MapPoint { x: 0.0, y: 0.0 },
            direction: MapPoint { x: 1.0, y: 0.0 },
            right: MapNodeChild::Node(0),
            left: MapNodeChild::Subsector(0),
        }];
        assert_eq!(
            validate_bsp(&nodes, 1),
            Err(RuntimeMapError::BspCycle { node: 0 })
        );
    }

    #[test]
    fn grid_matches_all_linedef_collision_oracle_at_boundaries_and_fixtures() {
        let boundary_wall = (
            MapPoint { x: 128.0, y: -100.0 },
            MapPoint { x: 128.0, y: 100.0 },
            Some(0),
            None,
            0,
        );
        let portal = (
            MapPoint { x: -64.0, y: -100.0 },
            MapPoint { x: -64.0, y: 100.0 },
            Some(0),
            Some(1),
            0,
        );
        let level = RuntimeLevel::test_level(
            &[(0.0, 128.0), (24.0, 80.0)],
            &[boundary_wall, portal],
            MapPoint { x: 0.0, y: 0.0 },
        );
        for point in [
            MapPoint { x: 111.0, y: 0.0 },
            MapPoint { x: 112.0, y: 0.0 },
            MapPoint { x: 144.0, y: 0.0 },
            MapPoint { x: -64.0, y: 0.0 },
            MapPoint { x: 0.0, y: 500.0 },
        ] {
            assert_grid_matches_oracle(&level, point);
        }
    }

    #[test]
    fn grid_overflow_lines_and_fallback_queries_remain_collision_candidates() {
        let extreme = (
            MapPoint { x: -1_000_000_000.0, y: 0.0 },
            MapPoint { x: 1_000_000_000.0, y: 0.0 },
            Some(0),
            None,
            0,
        );
        let nearby = (
            MapPoint { x: 256.0, y: -16.0 },
            MapPoint { x: 256.0, y: 16.0 },
            Some(0),
            None,
            0,
        );
        let level = RuntimeLevel::test_level(
            &[(0.0, 128.0)],
            &[extreme, nearby],
            MapPoint { x: 0.0, y: 0.0 },
        );
        assert_grid_matches_oracle(&level, MapPoint { x: 0.0, y: 0.0 });
        assert_eq!(
            level
                .line_candidates(
                    MapPoint { x: -16.0, y: -16.0 },
                    MapPoint { x: 16.0, y: 16.0 },
                )
                .len(),
            1
        );
        let oversized = level.line_candidates(
            MapPoint { x: -1_000_000.0, y: -1_000_000.0 },
            MapPoint { x: 1_000_000.0, y: 1_000_000.0 },
        );
        assert_eq!(oversized.len(), level.lines().len());
        let outside = level.line_candidates(
            MapPoint { x: f64::INFINITY, y: 0.0 },
            MapPoint { x: f64::INFINITY, y: 1.0 },
        );
        assert_eq!(outside.len(), level.lines().len());
    }

    #[test]
    fn grid_prunes_unrelated_candidates_without_reordering() {
        let lines = [
            (
                MapPoint { x: 0.0, y: -64.0 },
                MapPoint { x: 0.0, y: 64.0 },
                Some(0),
                None,
                0,
            ),
            (
                MapPoint { x: 256.0, y: -64.0 },
                MapPoint { x: 256.0, y: 64.0 },
                Some(0),
                None,
                0,
            ),
            (
                MapPoint { x: 512.0, y: -64.0 },
                MapPoint { x: 512.0, y: 64.0 },
                Some(0),
                None,
                0,
            ),
            (
                MapPoint { x: 768.0, y: -64.0 },
                MapPoint { x: 768.0, y: 64.0 },
                Some(0),
                None,
                0,
            ),
        ];
        let level = RuntimeLevel::test_level(
            &[(0.0, 128.0)],
            &lines,
            MapPoint { x: 0.0, y: 0.0 },
        );
        let candidates = level.line_candidates(
            MapPoint { x: -16.0, y: -16.0 },
            MapPoint { x: 16.0, y: 16.0 },
        );
        assert_eq!(candidates, [0]);
        let far = level.line_candidates(
            MapPoint { x: 500.0, y: -16.0 },
            MapPoint { x: 780.0, y: 16.0 },
        );
        assert_eq!(far, [2, 3]);
    }
}
