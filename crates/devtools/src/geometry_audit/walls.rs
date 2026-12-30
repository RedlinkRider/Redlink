//! Accounts for the walls of every line side that has segs.
//!
//! Each side is laid flat, as map units from its viewer's left by height, so
//! that a wall is a polygon there. Which parts a side needs follows
//! `R_StoreWallRange` and `P_LoadSegs`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use redlink_definitions::{
    MapLinedef, MapSector, MapSeg, MapSidedef, MapVertex,
};
use redlink_render::mesh::{PlaneKind, ScenePlane, SceneVertex, SurfaceOwner};
use redlink_resources::{DecodedMap, LumpName};

use super::Reason;
use super::polygon::{
    Bounds, Polygon, centroid, doubled_area, wide_enough, without,
};

/// `ML_TWOSIDED`: without it, a line is a solid wall on both sides.
const TWO_SIDED: u32 = 0x04;
/// `ML_DONTPEGBOTTOM`: a masked middle stands on the floor.
const LOWER_UNPEGGED: u32 = 0x10;
pub(super) const SKY_FLAT: &str = "F_SKY1";
/// How tall a wall is made to check that moving sectors uncover it.
const STEP: f32 = 64.0;
const EYE_HEIGHT: f32 = 41.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Part {
    Lower,
    Middle,
    Upper,
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Lower => "lower",
            Self::Middle => "middle",
            Self::Upper => "upper",
        })
    }
}

/// A part of a line side that is missing, wholly or in part.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WallFinding {
    pub(super) line: usize,
    /// 0 for the front, 1 for the back.
    pub(super) side: usize,
    pub(super) part: Part,
    /// Whether it is missing only once a sector beside it has moved.
    pub(super) moved: bool,
    pub(super) reason: Reason,
    /// Square map units of wall that are missing.
    pub(super) area: f64,
    /// A spot on the largest missing piece, and its height.
    pub(super) at: (MapVertex, f64),
}

/// What an audit of walls found.
#[derive(Debug, Default)]
pub(super) struct WallReport {
    /// How many wall parts were looked for, once for each height tried.
    pub(super) checked: usize,
    pub(super) findings: Vec<WallFinding>,
}

/// The map as the original's wall drawing sees it.
pub(super) struct WallMap {
    pub(super) vertices: Vec<MapVertex>,
    pub(super) linedefs: Vec<MapLinedef>,
    pub(super) sidedefs: Vec<MapSidedef>,
    pub(super) sectors: Vec<MapSector>,
    pub(super) segs: Vec<MapSeg>,
    /// Sectors whose floor or ceiling can move.
    pub(super) moving: BTreeSet<usize>,
    /// The control sector of each sector with deep water. From between its
    /// planes, `R_FakeFlat` gives the sector the heights of its control.
    pub(super) water: BTreeMap<usize, usize>,
}

/// One side of a line, as its viewer sees it.
struct LineSide<'a> {
    left: MapVertex,
    /// The direction to the right, of length 1.
    along: (f64, f64),
    length: f64,
    sidedef: &'a MapSidedef,
    /// The sector behind it, if it can be seen through.
    opposite: Option<usize>,
    flags: u32,
}

/// The heights of every sector's planes, laid out as a scene reads them.
#[derive(Clone)]
struct Heights(Vec<f32>);

impl Heights {
    fn of(&self, sector: usize, kind: PlaneKind) -> f32 {
        let index = ScenePlane { sector, kind }.height_index();
        self.0.get(index).copied().unwrap_or(0.0)
    }

    fn floor(&self, sector: usize) -> f32 {
        self.of(sector, PlaneKind::Floor)
    }

    fn ceiling(&self, sector: usize) -> f32 {
        self.of(sector, PlaneKind::Ceiling)
    }

    /// The same with one plane moved.
    fn with(mut self, sector: usize, kind: PlaneKind, height: f32) -> Self {
        let index = ScenePlane { sector, kind }.height_index();
        if let Some(slot) = self.0.get_mut(index) {
            *slot = height;
        }
        self
    }
}

/// A part that the original draws between two heights.
struct Needed {
    part: Part,
    texture: Option<LumpName>,
    bottom: f64,
    top: f64,
}

impl WallMap {
    pub(super) fn new(
        map: &DecodedMap,
        moving: BTreeSet<usize>,
        water: BTreeMap<usize, usize>,
    ) -> Self {
        Self {
            vertices: map.vertices().collect(),
            linedefs: map.linedefs().collect(),
            sidedefs: map.sidedefs().collect(),
            sectors: map.sectors().collect(),
            segs: map.segs().collect(),
            moving,
            water,
        }
    }

    /// The sector whose heights `sector` shows.
    fn shown(&self, sector: usize) -> usize {
        self.water.get(&sector).copied().unwrap_or(sector)
    }

    /// Finds the missing walls among the triangles of a scene.
    /// `texture_height` knows every defined texture, and `complete` appends
    /// to a table of plane heights what the scene needs besides.
    pub(super) fn audit(
        &self,
        scene: (&[SceneVertex], &[u32]),
        texture_height: impl Fn(LumpName) -> Option<f64>,
        complete: impl Fn(&mut Vec<f32>),
    ) -> WallReport {
        let walls = self.triangles_by_line(scene);
        let start = Heights(
            self.sectors
                .iter()
                .flat_map(|sector| [sector.floor_height, sector.ceiling_height])
                .map(|height| height as f32)
                .collect(),
        );
        let mut report = WallReport::default();
        let spans = self.seen_spans();
        let sides = spans.iter().enumerate().flat_map(|(line, sides)| {
            sides.iter().enumerate().map(move |(side, at)| (line, side, at))
        });
        for (line, side, spans) in sides.filter(|(.., at)| !at.is_empty()) {
            let (Some(viewed), Some(triangles)) =
                (self.line_side(line, side), walls.get(line))
            else {
                continue;
            };
            let mut found = Vec::new();
            let moved = self.moved_heights(&viewed, &start);
            let states = std::iter::once((false, start.clone()))
                .chain(moved.into_iter().map(|heights| (true, heights)));
            for (moved, mut heights) in states {
                let needed = self.needed(&viewed, &heights, &texture_height);
                complete(&mut heights.0);
                let eye = EYE_HEIGHT
                    + heights.floor(self.shown(viewed.sidedef.sector));
                let drawn = viewed.lay_flat(triangles, &heights, eye);
                for needed in needed {
                    if needed.bottom >= needed.top {
                        continue;
                    }
                    let textured =
                        needed.texture.and_then(&texture_height).is_some();
                    // A moved part is listed once, and only if textured.
                    if moved && (found.contains(&needed.part) || !textured) {
                        continue;
                    }
                    report.checked += 1;
                    let Some((area, spot)) = missing(spans, &needed, &drawn)
                    else {
                        continue;
                    };
                    found.push(needed.part);
                    report.findings.push(WallFinding {
                        line,
                        side,
                        part: needed.part,
                        moved,
                        reason: if textured {
                            Reason::Unexplained
                        } else {
                            Reason::NoTexture
                        },
                        area,
                        at: (viewed.at(spot.x), spot.y),
                    });
                }
            }
        }
        report
    }

    fn triangles_by_line<'a>(
        &self,
        (vertices, indices): (&'a [SceneVertex], &[u32]),
    ) -> Vec<Vec<[&'a SceneVertex; 3]>> {
        let mut walls = vec![Vec::new(); self.linedefs.len()];
        for triangle in indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] =
                triangle.map(|index| vertices.get(index as usize))
            else {
                continue;
            };
            if let SurfaceOwner::Line(line) = a.owner
                && let Some(wall) = walls.get_mut(line)
            {
                wall.push([a, b, c]);
            }
        }
        walls
    }

    /// The stretches that segs cover of the front and back of each line.
    fn seen_spans(&self) -> Vec<[Vec<[f64; 2]>; 2]> {
        let mut spans = vec![[const { Vec::new() }; 2]; self.linedefs.len()];
        for seg in &self.segs {
            let (Some(line), side) = (seg.linedef, usize::from(seg.direction))
            else {
                continue;
            };
            let (Some(viewed), Some(start), Some(end)) = (
                self.line_side(line, side),
                self.vertices.get(seg.start),
                self.vertices.get(seg.end),
            ) else {
                continue;
            };
            // Node builders round the ends of segs.
            let [from, to] = [start, end]
                .map(|end| viewed.distance(*end).clamp(0.0, viewed.length));
            if from < to
                && let Some(spans) =
                    spans.get_mut(line).and_then(|line| line.get_mut(side))
            {
                spans.push([from, to]);
            }
        }
        spans
    }

    fn line_side(&self, line: usize, side: usize) -> Option<LineSide<'_>> {
        let linedef = self.linedefs.get(line)?;
        let (own, other, left, right) = match side {
            0 => (linedef.front, linedef.back, linedef.start, linedef.end),
            1 => (linedef.back, linedef.front, linedef.end, linedef.start),
            _ => return None,
        };
        let (left, right) =
            (*self.vertices.get(left)?, *self.vertices.get(right)?);
        let (dx, dy) = (right.x - left.x, right.y - left.y);
        let length = dx.hypot(dy);
        let exists =
            |sidedef: &&MapSidedef| sidedef.sector < self.sectors.len();
        let opposite = other
            .filter(|_| linedef.flags & TWO_SIDED != 0)
            .and_then(|other| self.sidedefs.get(other))
            .filter(exists);
        (length > 0.0).then_some(LineSide {
            left,
            along: (dx / length, dy / length),
            length,
            sidedef: self.sidedefs.get(own?).filter(exists)?,
            opposite: opposite.map(|sidedef| sidedef.sector),
            flags: linedef.flags,
        })
    }

    fn needed(
        &self,
        side: &LineSide<'_>,
        heights: &Heights,
        texture_height: impl Fn(LumpName) -> Option<f64>,
    ) -> Vec<Needed> {
        let sidedef = side.sidedef;
        let planes = |sector| {
            let shown = self.shown(sector);
            [heights.floor(shown), heights.ceiling(shown)].map(f64::from)
        };
        let [floor, ceiling] = planes(sidedef.sector);
        let Some(opposite) = side.opposite else {
            return vec![Needed {
                part: Part::Middle,
                texture: sidedef.middle,
                bottom: floor,
                top: ceiling,
            }];
        };
        let [far_floor, far_ceiling] = planes(opposite);
        let mut needed = vec![Needed {
            part: Part::Lower,
            texture: sidedef.lower,
            bottom: floor,
            top: far_floor.min(ceiling),
        }];
        let is_sky = |sector: usize| {
            self.sectors
                .get(sector)
                .and_then(|sector| sector.ceiling_flat)
                .is_some_and(|flat| flat.as_str() == SKY_FLAT)
        };
        // Sky on both sides hides the difference in height.
        if !(is_sky(sidedef.sector) && is_sky(opposite)) {
            needed.push(Needed {
                part: Part::Upper,
                texture: sidedef.upper,
                bottom: far_ceiling.max(floor),
                top: ceiling,
            });
        }
        // Drawn once, and only in the opening.
        if let Some(height) = sidedef.middle.and_then(texture_height) {
            let (low, high) = (floor.max(far_floor), ceiling.min(far_ceiling));
            let top = f64::from(sidedef.y_offset)
                + if side.flags & LOWER_UNPEGGED != 0 {
                    low + height
                } else {
                    high
                };
            needed.push(Needed {
                part: Part::Middle,
                texture: sidedef.middle,
                bottom: low.max(top - height),
                top: high.min(top),
            });
        }
        needed
    }

    /// Plane heights that uncover each part of `side`, as far as the sectors
    /// beside it can move.
    fn moved_heights(
        &self,
        side: &LineSide<'_>,
        start: &Heights,
    ) -> Vec<Heights> {
        use PlaneKind::{Ceiling, Floor};
        let own = self.shown(side.sidedef.sector);
        let far = side.opposite.map_or(own, |far| self.shown(far));
        let moves = |sector| self.moving.contains(&sector);
        if !moves(own) && !moves(far) {
            return Vec::new();
        }
        let above = start.floor(own).max(start.floor(far)) + 2.0 * STEP;
        let mut open = start.clone();
        for sector in [own, far] {
            if moves(sector) {
                open = open.with(sector, Ceiling, above);
            }
        }
        if far == own {
            return vec![open];
        }
        let (lower, upper) = (open.clone(), open.clone());
        let (lower, upper) = if moves(far) {
            (
                lower.with(far, Floor, open.floor(own) + STEP),
                upper.with(far, Ceiling, open.ceiling(own) - STEP),
            )
        } else {
            (
                lower.with(own, Floor, open.floor(far) - STEP),
                upper.with(own, Ceiling, open.ceiling(far) + STEP),
            )
        };
        vec![open, lower, upper]
    }
}

impl LineSide<'_> {
    /// How far to the right of the left end `point` lies.
    fn distance(&self, point: MapVertex) -> f64 {
        (point.x - self.left.x) * self.along.0
            + (point.y - self.left.y) * self.along.1
    }

    fn at(&self, distance: f64) -> MapVertex {
        MapVertex {
            x: self.left.x + self.along.0 * distance,
            y: self.left.y + self.along.1 * distance,
        }
    }

    /// The triangles that face this side, seen from the height `eye` with the
    /// planes at `heights`.
    fn lay_flat(
        &self,
        triangles: &[[&SceneVertex; 3]],
        heights: &Heights,
        eye: f32,
    ) -> Vec<Polygon> {
        triangles
            .iter()
            .filter_map(|triangle| {
                let corners: Option<Polygon> = triangle
                    .iter()
                    .map(|vertex| {
                        let (height, _) =
                            vertex.resolve(&heights.0, eye, 0.0)?;
                        let point = MapVertex {
                            x: f64::from(vertex.position.x),
                            y: -f64::from(vertex.position.z),
                        };
                        Some(MapVertex {
                            x: self.distance(point),
                            y: f64::from(height),
                        })
                    })
                    .collect();
                // Clockwise ones show their back.
                corners.filter(|corners| doubled_area(corners) > 0.0)
            })
            .collect()
    }
}

/// How much of a needed part nothing `drawn` covers along `spans`, and the
/// middle of the largest piece.
fn missing(
    spans: &[[f64; 2]],
    needed: &Needed,
    drawn: &[Polygon],
) -> Option<(f64, MapVertex)> {
    let mut left: Vec<_> = spans
        .iter()
        .filter_map(|[from, to]| {
            Bounds::of(&[
                MapVertex { x: *from, y: needed.bottom },
                MapVertex { x: *to, y: needed.top },
            ])
        })
        .map(Bounds::corners)
        .collect();
    for triangle in drawn {
        left = without(left, triangle);
    }
    let left = wide_enough(left);
    let largest = left
        .iter()
        .max_by(|a, b| doubled_area(a).total_cmp(&doubled_area(b)))?;
    let doubled: f64 = left.iter().map(|part| doubled_area(part)).sum();
    Some((doubled / 2.0, centroid(largest)))
}

#[cfg(test)]
mod tests;
