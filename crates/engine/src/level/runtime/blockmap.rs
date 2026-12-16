//! The original blockmap's grid, which decides which things a hitscan can
//! hit. Source: `P_PathTraverse`.

use redlink_resources::DecodedMap;

use super::{MapPoint, RuntimeActor, RuntimeLevel};

const BLOCK_SIZE: f64 = 128.0;
/// Node builders place the grid this far below and left of the lowest
/// vertex, the origin used when a map has no usable `BLOCKMAP`.
const BUILDER_MARGIN: f64 = 8.0;
/// Blocks the original walks along a trace before giving up.
const MAX_BLOCK_STEPS: usize = 64;

/// The grid origin from `BLOCKMAP`'s header, or the node builders' usual
/// one below and left of its vertices.
pub(super) fn blockmap_origin(map: &DecodedMap) -> MapPoint {
    let header = map
        .source_lumps()
        .find(|lump| lump.name() == "BLOCKMAP")
        .and_then(|lump| lump.bytes().first_chunk::<4>())
        .map(|&[x_low, x_high, y_low, y_high]| MapPoint {
            x: f64::from(i16::from_le_bytes([x_low, x_high])),
            y: f64::from(i16::from_le_bytes([y_low, y_high])),
        });
    header.unwrap_or_else(|| {
        lowest_corner(map.vertices().map(|v| MapPoint { x: v.x, y: v.y }))
    })
}

/// The blocks along x and y from `origin` to the farthest vertex.
pub(super) fn block_extent(origin: MapPoint, map: &DecodedMap) -> (i64, i64) {
    map.vertices().fold((0, 0), |(columns, rows), vertex| {
        let (x, y) = block_of(origin, MapPoint { x: vertex.x, y: vertex.y });
        (columns.max(x + 1), rows.max(y + 1))
    })
}

/// The point below and left of every point in `points` by the builders'
/// margin.
pub(super) fn lowest_corner(
    points: impl Iterator<Item = MapPoint>,
) -> MapPoint {
    let (x, y) = points.fold((f64::INFINITY, f64::INFINITY), |(x, y), p| {
        (x.min(p.x), y.min(p.y))
    });
    if x.is_finite() && y.is_finite() {
        MapPoint { x: x - BUILDER_MARGIN, y: y - BUILDER_MARGIN }
    } else {
        MapPoint { x: 0.0, y: 0.0 }
    }
}

/// The blocks a shot passes through, when the level reproduces the
/// original's blockmap misses.
pub(crate) struct ShotBlocks {
    origin: MapPoint,
    blocks: Option<CrossedBlocks>,
}

/// The blocks a trace crosses, in order, at most [`MAX_BLOCK_STEPS`].
pub(crate) struct CrossedBlocks {
    blocks: [(i64, i64); MAX_BLOCK_STEPS],
    len: usize,
}

impl CrossedBlocks {
    fn push(&mut self, block: (i64, i64)) {
        if let Some(slot) = self.blocks.get_mut(self.len) {
            *slot = block;
            self.len += 1;
        }
    }
}

impl std::ops::Deref for CrossedBlocks {
    type Target = [(i64, i64)];

    fn deref(&self) -> &[(i64, i64)] {
        self.blocks.get(..self.len).unwrap_or_default()
    }
}

impl ShotBlocks {
    /// Whether a thing centred at `center` is found by the shot: it is
    /// unless its centre's block is one the shot never crosses.
    pub(crate) fn reaches(&self, center: MapPoint) -> bool {
        self.blocks.as_ref().is_none_or(|blocks| {
            blocks.contains(&block_of(self.origin, center))
        })
    }
}

impl RuntimeLevel {
    /// The blockmap grid's corner, from `BLOCKMAP`'s header. Source:
    /// `bmaporgx`, `bmaporgy`.
    #[must_use]
    pub const fn blockmap_origin(&self) -> MapPoint {
        self.blockmap_origin
    }

    /// The lines in the blockmap blocks a trace from `start` to `end`
    /// crosses, as `P_PathTraverse` finds them.
    pub(crate) fn lines_in_crossed_blocks(
        &self,
        start: MapPoint,
        end: MapPoint,
    ) -> super::line_candidates::LineCandidates {
        let origin = self.blockmap_origin;
        let blocks = crossed_blocks(origin, start, end);
        let corner = |(x, y): (i64, i64)| MapPoint {
            x: origin.x + x as f64 * BLOCK_SIZE,
            y: origin.y + y as f64 * BLOCK_SIZE,
        };
        let min_x = blocks.iter().map(|block| block.0).min().unwrap_or(0);
        let min_y = blocks.iter().map(|block| block.1).min().unwrap_or(0);
        let max_x = blocks.iter().map(|block| block.0).max().unwrap_or(0);
        let max_y = blocks.iter().map(|block| block.1).max().unwrap_or(0);
        let (low, high) =
            (corner((min_x, min_y)), corner((max_x + 1, max_y + 1)));
        self.line_candidates(low, high)
            .into_iter()
            .filter(|&index| {
                self.line(index).is_some_and(|line| {
                    blocks.iter().any(|&block| {
                        let min = corner(block);
                        let max = corner((block.0 + 1, block.1 + 1));
                        segment_touches_box(line.start, line.end, min, max)
                    })
                })
            })
            .collect()
    }

    /// The actors a shot from `start` to `end` may hit, in no particular
    /// order: those whose center is in a block it crosses, when the level
    /// reproduces the original's blockmap misses, else those near its path.
    pub(crate) fn shot_actors<'a>(
        &'a self,
        shot: &'a ShotBlocks,
        start: MapPoint,
        end: MapPoint,
    ) -> impl Iterator<Item = &'a RuntimeActor> {
        let crossed = shot.blocks.as_deref().map(|blocks| {
            blocks.iter().flat_map(|&block| self.actors.in_block(block))
        });
        let near_path = shot.blocks.is_none().then(|| {
            self.actors.in_box(
                MapPoint { x: start.x.min(end.x), y: start.y.min(end.y) },
                MapPoint { x: start.x.max(end.x), y: start.y.max(end.y) },
            )
        });
        crossed.into_iter().flatten().chain(near_path.into_iter().flatten())
    }

    pub(crate) fn shot_blocks(
        &self,
        start: MapPoint,
        end: MapPoint,
    ) -> ShotBlocks {
        let origin = self.blockmap_origin;
        // QUIRK: a shot misses things outside the blocks it crosses, as in
        // `P_PathTraverse`. Switched by `blockmap_hitscan_miss`.
        let blocks = self
            .profile
            .flags
            .blockmap_hitscan_miss
            .then(|| crossed_blocks(origin, start, end));
        ShotBlocks { origin, blocks }
    }
}

/// Whether the segment from `start` to `end` touches the box from `min` to
/// `max`.
fn segment_touches_box(
    start: MapPoint,
    end: MapPoint,
    min: MapPoint,
    max: MapPoint,
) -> bool {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for (from, delta, lower, upper) in [
        (start.x, end.x - start.x, min.x, max.x),
        (start.y, end.y - start.y, min.y, max.y),
    ] {
        if delta == 0.0 {
            if from < lower || from > upper {
                return false;
            }
            continue;
        }
        let (a, b) = ((lower - from) / delta, (upper - from) / delta);
        low = low.max(a.min(b));
        high = high.min(a.max(b));
        if low > high {
            return false;
        }
    }
    true
}

pub(super) fn block_of(origin: MapPoint, point: MapPoint) -> (i64, i64) {
    let cell = |value: f64, origin: f64| {
        ((value - origin) / BLOCK_SIZE).floor() as i64
    };
    (cell(point.x, origin.x), cell(point.y, origin.y))
}

/// The blocks from `start` to `end` in order, stepping across one block
/// edge at a time. A start exactly on a block edge moves one unit off it,
/// as the original does.
fn crossed_blocks(
    origin: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> CrossedBlocks {
    let nudge = |value: f64, origin: f64| {
        if (value - origin).rem_euclid(BLOCK_SIZE) == 0.0 {
            value + 1.0
        } else {
            value
        }
    };
    let start =
        MapPoint { x: nudge(start.x, origin.x), y: nudge(start.y, origin.y) };
    let mut block = block_of(origin, start);
    let last = block_of(origin, end);
    let delta = MapPoint { x: end.x - start.x, y: end.y - start.y };
    // Per axis: the block step, the trace fraction at the next edge and
    // the fraction between edges.
    let axis = |from: f64, delta: f64, origin: f64, block: i64| {
        if delta == 0.0 {
            return (0, f64::INFINITY, f64::INFINITY);
        }
        let step = if delta > 0.0 { 1 } else { -1 };
        let edge =
            origin + BLOCK_SIZE * (block + i64::from(delta > 0.0)) as f64;
        (step, (edge - from) / delta, BLOCK_SIZE / delta.abs())
    };
    let (step_x, mut next_x, across_x) =
        axis(start.x, delta.x, origin.x, block.0);
    let (step_y, mut next_y, across_y) =
        axis(start.y, delta.y, origin.y, block.1);
    let mut blocks =
        CrossedBlocks { blocks: [(0, 0); MAX_BLOCK_STEPS], len: 0 };
    blocks.push(block);
    while block != last && blocks.len() < MAX_BLOCK_STEPS {
        if next_x < next_y {
            block.0 += step_x;
            next_x += across_x;
        } else {
            block.1 += step_y;
            next_y += across_y;
        }
        blocks.push(block);
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::{MapPoint, RuntimeLevel, crossed_blocks};
    use crate::player::{ActorTracePoint, trace_actors};

    fn point(x: f64, y: f64) -> MapPoint {
        MapPoint { x, y }
    }

    #[test]
    fn a_diagonal_shot_crosses_one_edge_at_a_time() {
        let blocks =
            crossed_blocks(point(0., 0.), point(10., 20.), point(300., 200.));
        assert_eq!(*blocks, [(0, 0), (1, 0), (1, 1), (2, 1)]);
    }

    #[test]
    fn a_shot_backwards_from_a_block_edge_starts_one_unit_off_it() {
        let blocks =
            crossed_blocks(point(0., 0.), point(128., 10.), point(0., 10.));
        assert_eq!(*blocks, [(1, 0), (0, 0)]);
    }

    #[test]
    fn a_shot_misses_a_thing_centred_in_a_block_it_never_crosses() {
        let lines = [
            (point(-512., -512.), point(512., -512.), Some(0), None, 0),
            (point(512., -512.), point(512., 512.), Some(0), None, 0),
            (point(512., 512.), point(-512., 512.), Some(0), None, 0),
            (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
        ];
        let mut level =
            RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
        // Blocks start at y = -520 + 128 * 5 = 120; the zombieman's box
        // reaches down to 110, over a shot along y = 115.
        level.add_test_monster(point(0., 130.), 3004);
        let shot = |x| ActorTracePoint { position: point(x, 115.), z: 32. };
        assert!(trace_actors(&level, shot(-300.), shot(300.), None).is_empty());
        level.profile.flags.blockmap_hitscan_miss = false;
        assert_eq!(
            trace_actors(&level, shot(-300.), shot(300.), None).len(),
            1
        );
    }
}
