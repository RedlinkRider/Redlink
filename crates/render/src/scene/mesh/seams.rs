//! Gives surfaces that meet the same corners along their common edge.
//!
//! Where a corner of one surface lies partway along another's edge, rounding
//! puts the two edges a hair apart, and single pixels between them stay
//! uncovered.

use std::collections::HashMap;

use redlink_resources::MapVertex;

use super::line_grid::LineGrid;
use super::{SceneBatch, SceneError, SceneVertex};

/// How far apart rounding puts points that stand for the same one, in units.
/// A larger value folds over thin triangles.
const TOLERANCE: f64 = 1.0 / 512.0;

/// Splits each level edge at the corners that lie on it. Masked textures
/// keep their quads: what shows past them is covered by other surfaces.
pub(super) fn join_seams(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    batches: &mut [SceneBatch],
) -> Result<(), SceneError> {
    let (corners, corner_of) = merge_corners(vertices);
    let mut seams = Seams {
        grid: LineGrid::new(corners.iter().map(|corner| (*corner, *corner))),
        vertices,
        corners,
        corner_of,
        on_edges: HashMap::new(),
        triangles: Vec::with_capacity(indices.len() / 3),
    };
    for batch in batches {
        let start = batch.first_index as usize;
        let range = indices
            .get(start..start + batch.index_count as usize)
            .unwrap_or_default();
        let first = seams.triangles.len();
        for triangle in range.as_chunks::<3>().0 {
            let [a, b, c] = *triangle;
            let points = [
                seams.points_on(a, b)?,
                seams.points_on(b, c)?,
                seams.points_on(c, a)?,
            ];
            seams.split(*triangle, points.each_ref().map(Vec::as_slice));
        }
        let count = |triangles: usize| {
            u32::try_from(triangles * 3)
                .map_err(|_| SceneError::TooManyVertices)
        };
        batch.first_index = count(first)?;
        batch.index_count = count(seams.triangles.len() - first)?;
    }
    *indices = seams.triangles.into_flattened();
    Ok(())
}

struct Seams<'a> {
    vertices: &'a mut Vec<SceneVertex>,
    /// Horizontal positions of the surfaces' corners, each once.
    corners: Vec<MapVertex>,
    /// Corner of each vertex the surfaces had at first.
    corner_of: Vec<usize>,
    grid: LineGrid,
    /// Corners between two others, in order from the lower index.
    on_edges: HashMap<(usize, usize), Vec<usize>>,
    triangles: Vec<[u32; 3]>,
}

impl Seams<'_> {
    /// Splits a triangle at the points on its sides: as a fan around the
    /// corner across from the first side with any, whose outer triangles
    /// take the other two sides.
    fn split(&mut self, mut triangle: [u32; 3], mut points: [&[u32]; 3]) {
        let Some(side) = points.iter().position(|side| !side.is_empty()) else {
            self.triangles.push(triangle);
            return;
        };
        triangle.rotate_left(side);
        points.rotate_left(side);
        let [mut left, to, across] = triangle;
        let [on_side, after, mut before] = points;
        for right in on_side {
            self.split([left, *right, across], [&[], &[], before]);
            left = *right;
            before = &[];
        }
        self.split([left, to, across], [&[], after, &[]]);
    }

    /// New vertices at the corners between the ends of a level edge, in
    /// order.
    fn points_on(
        &mut self,
        from: u32,
        to: u32,
    ) -> Result<Vec<u32>, SceneError> {
        let get = |index: u32| {
            let index = index as usize;
            Some((*self.vertices.get(index)?, *self.corner_of.get(index)?))
        };
        let (Some((a, start)), Some((b, end))) = (get(from), get(to)) else {
            return Ok(Vec::new());
        };
        if a.masked.is_some() || a.height != b.height || start == end {
            return Ok(Vec::new());
        }
        let ends = (start.min(end), start.max(end));
        let mut on_edge = self
            .on_edges
            .entry(ends)
            .or_insert_with(|| corners_between(&self.corners, &self.grid, ends))
            .clone();
        if start > end {
            on_edge.reverse();
        }
        let (from, to) = (a.position, b.position);
        let length = (to.x - from.x).hypot(to.z - from.z);
        on_edge
            .into_iter()
            .filter_map(|corner| self.corners.get(corner))
            .map(|corner| {
                let index = u32::try_from(self.vertices.len())
                    .map_err(|_| SceneError::TooManyVertices)?;
                let mut vertex = a;
                vertex.position.x = corner.x as f32;
                vertex.position.z = -corner.y as f32;
                let share = (vertex.position.x - from.x)
                    .hypot(vertex.position.z - from.z)
                    / length;
                let [u, v] = a.uv;
                vertex.uv =
                    [u + (b.uv[0] - u) * share, v + (b.uv[1] - v) * share];
                self.vertices.push(vertex);
                Ok(index)
            })
            .collect()
    }
}

fn corners_between(
    corners: &[MapVertex],
    grid: &LineGrid,
    ends: (usize, usize),
) -> Vec<usize> {
    let (Some(start), Some(end)) =
        (corners.get(ends.0).copied(), corners.get(ends.1).copied())
    else {
        return Vec::new();
    };
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length = dx.hypot(dy);
    let mut between: Vec<_> = grid
        .along(start, end)
        .into_iter()
        .filter_map(|index| {
            let corner = corners.get(index)?;
            let (x, y) = (corner.x - start.x, corner.y - start.y);
            let along = (x * dx + y * dy) / length;
            let off = (x * dy - y * dx) / length;
            (off.abs() <= TOLERANCE
                && along > TOLERANCE
                && along < length - TOLERANCE)
                .then_some((along, index))
        })
        .collect();
    between.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    between.into_iter().map(|(_, index)| index).collect()
}

/// Moves corners a rounding error apart to the first of them. Returns each
/// corner once, and the corner of each vertex.
fn merge_corners(vertices: &mut [SceneVertex]) -> (Vec<MapVertex>, Vec<usize>) {
    let mut corners: Vec<MapVertex> = Vec::new();
    let mut cells: HashMap<(i64, i64), usize> = HashMap::new();
    let cell = |value: f64| (value / TOLERANCE).round() as i64;
    let corner_of = vertices
        .iter_mut()
        .map(|vertex| {
            let point = MapVertex {
                x: f64::from(vertex.position.x),
                y: -f64::from(vertex.position.z),
            };
            if vertex.masked.is_some() {
                return usize::MAX;
            }
            let (column, row) = (cell(point.x), cell(point.y));
            let known = cells.get(&(column, row)).copied().or_else(|| {
                (-1..=1)
                    .flat_map(|x| (-1..=1).map(move |y| (column + x, row + y)))
                    .find_map(|near| cells.get(&near).copied())
            });
            let index = known.unwrap_or_else(|| {
                cells.insert((column, row), corners.len());
                corners.push(point);
                corners.len() - 1
            });
            if let Some(corner) = corners.get(index) {
                vertex.position.x = corner.x as f32;
                vertex.position.z = -corner.y as f32;
            }
            index
        })
        .collect();
    (corners, corner_of)
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::super::{
        ScenePlane, SurfaceKind, SurfaceOwner, TextureScroll, VertexLight,
        unlimited,
    };
    use super::*;

    fn vertex([x, y]: [f32; 2]) -> SceneVertex {
        SceneVertex {
            position: Vec3::new(x, 0.0, -y),
            uv: [x / 64.0, -y / 64.0],
            height: unlimited(ScenePlane::floor(0)),
            texture_anchor: None,
            masked: None,
            light: VertexLight {
                sector: 0,
                colormap: None,
                surface: SurfaceKind::Plane,
            },
            owner: SurfaceOwner::Subsector(0),
            scroll: TextureScroll::default(),
        }
    }

    #[test]
    fn an_edge_splits_at_the_corners_of_its_neighbours() {
        // Below y = 0 one triangle, above it two that meet a hair off the
        // first one's edge, and whose common corner differs by as little.
        let mut vertices: Vec<_> = [
            [0.0, 0.0],
            [32.0, -32.0],
            [64.0, 0.0],
            [0.0, 0.0],
            [40.0, 0.001],
            [32.0, 32.0],
            [40.001, 0.0],
            [64.0, 0.0],
            [32.0, 32.0],
        ]
        .map(vertex)
        .into();
        let mut indices: Vec<_> = (0..9).collect();
        let batch = |first_index, index_count| SceneBatch {
            material: 0,
            first_index,
            index_count,
        };
        let mut batches = [batch(0, 3), batch(3, 6)];

        join_seams(&mut vertices, &mut indices, &mut batches).unwrap();

        assert_eq!(batches, [batch(0, 6), batch(6, 6)]);
        let triangles: Vec<_> = indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| {
                triangle.map(|index| {
                    let position = vertices[index as usize].position;
                    [position.x, -position.z]
                })
            })
            .collect();
        let shared = [40.0, 0.001];
        assert_eq!(
            triangles,
            [
                [[64.0, 0.0], shared, [32.0, -32.0]],
                [shared, [0.0, 0.0], [32.0, -32.0]],
                [[0.0, 0.0], shared, [32.0, 32.0]],
                [shared, [64.0, 0.0], [32.0, 32.0]],
            ]
        );
        let uv = vertices.last().unwrap().uv;
        assert!((uv[0] - 0.625).abs() < 1.0e-6 && uv[1] == 0.0);
    }
}
