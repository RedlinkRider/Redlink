//! Draw order of masked middle textures that share a plane.

use std::collections::HashMap;

use redlink_resources::{DecodedMap, MapNode, MapNodeChild, MapVertex};

/// Map units a masked middle moves toward its viewer for each overlapping
/// middle in its plane that the original draws before it.
pub(super) const MASKED_NUDGE: f32 = 1.0 / 16.0;

/// How far in front of two overlapping middles their order is looked up.
const VIEW_DISTANCE: f64 = 16.0;

/// A masked middle: its line, side (0 front, 1 back), and ends as seen.
type MaskedSide = (usize, usize, MapVertex, MapVertex);

/// Steps toward the viewer for masked middles in one plane, by line and side.
///
/// The original draws masked middles far to near in BSP order, so where two
/// overlap in one plane, the one whose leaf is visited first is on top.
pub(super) fn masked_steps(
    map: &DecodedMap,
    vertices: &[MapVertex],
) -> HashMap<(usize, usize), u32> {
    let sidedefs: Vec<_> = map.sidedefs().collect();
    let mut masked: Vec<MaskedSide> = Vec::new();
    for (index, line) in map.linedefs().enumerate() {
        let (Some(start), Some(end), Some(front), Some(back)) = (
            vertices.get(line.start),
            vertices.get(line.end),
            line.front,
            line.back,
        ) else {
            continue;
        };
        for (side, sidedef, a, b) in
            [(0, front, *start, *end), (1, back, *end, *start)]
        {
            if sidedefs.get(sidedef).is_some_and(|s| s.middle.is_some()) {
                masked.push((index, side, a, b));
            }
        }
    }
    let mut steps = HashMap::new();
    let mut leaves: Option<SegLeaves> = None;
    for (first, a) in masked.iter().enumerate() {
        for b in masked.iter().skip(first + 1) {
            let Some(view) = overlap_view(a, b) else { continue };
            let leaves = leaves.get_or_insert_with(|| SegLeaves::new(map));
            let (Some(leaf_a), Some(leaf_b)) =
                (leaves.at(a, view), leaves.at(b, view))
            else {
                continue;
            };
            let order = visit_order(&leaves.nodes, view);
            let rank = |leaf: usize| order.get(&leaf).copied();
            let winner = match (rank(leaf_a), rank(leaf_b)) {
                (Some(rank_a), Some(rank_b)) if rank_a < rank_b => a,
                (Some(_), Some(_)) => b,
                _ => continue,
            };
            *steps.entry((winner.0, winner.1)).or_insert(0) += 1;
        }
    }
    steps
}

/// A point in front of where two coplanar middles facing the same way
/// overlap, or `None` when they don't.
fn overlap_view(a: &MaskedSide, b: &MaskedSide) -> Option<MapVertex> {
    let (dx, dy) = (a.3.x - a.2.x, a.3.y - a.2.y);
    let cross = |x: f64, y: f64| dx * y - dy * x;
    let (bx, by) = (b.3.x - b.2.x, b.3.y - b.2.y);
    let length = dx.hypot(dy);
    if length == 0.0
        || cross(bx, by) != 0.0
        || dx * bx + dy * by <= 0.0
        || cross(b.2.x - a.2.x, b.2.y - a.2.y) != 0.0
    {
        return None;
    }
    let along = |point: MapVertex| {
        ((point.x - a.2.x) * dx + (point.y - a.2.y) * dy) / length
    };
    let low = along(b.2).max(0.0);
    let high = along(b.3).min(length);
    (high > low).then(|| {
        let middle = (low + high) / 2.0 / length;
        let out = VIEW_DISTANCE / length;
        MapVertex {
            x: a.2.x + dx * middle + dy * out,
            y: a.2.y + dy * middle - dx * out,
        }
    })
}

/// The BSP and the leaf of each SEG.
struct SegLeaves {
    nodes: Vec<MapNode>,
    segs: Vec<(usize, usize, MapVertex, usize)>,
}

impl SegLeaves {
    fn new(map: &DecodedMap) -> Self {
        let vertices: Vec<_> = map.vertices().collect();
        let all: Vec<_> = map.segs().collect();
        let mut segs = Vec::new();
        for (leaf, subsector) in map.subsectors().enumerate() {
            let end = subsector.first_seg.saturating_add(subsector.seg_count);
            for seg in all.get(subsector.first_seg..end).unwrap_or_default() {
                let (Some(line), Some(start)) =
                    (seg.linedef, vertices.get(seg.start))
                else {
                    continue;
                };
                segs.push((line, usize::from(seg.direction), *start, leaf));
            }
        }
        Self { nodes: map.nodes().collect(), segs }
    }

    /// Leaf of the SEG of `side` nearest the point across from `view`.
    fn at(&self, side: &MaskedSide, view: MapVertex) -> Option<usize> {
        let (dx, dy) = (side.3.x - side.2.x, side.3.y - side.2.y);
        let along = |point: MapVertex| {
            (point.x - side.2.x) * dx + (point.y - side.2.y) * dy
        };
        let target = along(view);
        self.segs
            .iter()
            .filter(|(line, direction, start, _)| {
                (*line, *direction) == (side.0, side.1)
                    && along(*start) <= target
            })
            .max_by(|first, second| along(first.2).total_cmp(&along(second.2)))
            .map(|(_, _, _, leaf)| *leaf)
    }
}

/// Order in which the original visits each leaf, front to back from `view`.
fn visit_order(nodes: &[MapNode], view: MapVertex) -> HashMap<usize, usize> {
    let mut order = HashMap::new();
    let mut seen = vec![false; nodes.len()];
    let mut pending = vec![
        nodes
            .len()
            .checked_sub(1)
            .map_or(MapNodeChild::Subsector(0), MapNodeChild::Node),
    ];
    while let Some(child) = pending.pop() {
        let index = match child {
            MapNodeChild::Subsector(leaf) => {
                let next = order.len();
                order.entry(leaf).or_insert(next);
                continue;
            }
            MapNodeChild::Node(index) => index,
        };
        let (Some(node), Some(seen)) = (nodes.get(index), seen.get_mut(index))
        else {
            continue;
        };
        if std::mem::replace(seen, true) {
            continue;
        }
        let right = crate::blend_order::right_is_near(
            [view.x, view.y],
            [node.x, node.y].map(f64::from),
            [node.dx, node.dy].map(f64::from),
        );
        let (near, far) = if right {
            (node.right, node.left)
        } else {
            (node.left, node.right)
        };
        pending.push(far);
        pending.push(near);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64) -> MapVertex {
        MapVertex { x, y }
    }

    #[test]
    fn overlapping_middles_in_one_plane_are_viewed_from_their_front() {
        // Both run north along x = 512, so their fronts face east.
        let long = (0, 0, point(512.0, 211.0), point(512.0, 256.0));
        let short = (1, 0, point(512.0, 217.0), point(512.0, 249.0));
        assert_eq!(overlap_view(&long, &short), Some(point(528.0, 233.0)));
        let facing_west = (2, 1, point(512.0, 249.0), point(512.0, 217.0));
        assert_eq!(overlap_view(&long, &facing_west), None);
        let beyond = (3, 0, point(512.0, 256.0), point(512.0, 300.0));
        assert_eq!(overlap_view(&long, &beyond), None);
    }

    #[test]
    fn zero_length_partition_visits_the_right_child_first() {
        let node = MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 0,
            right: MapNodeChild::Subsector(1),
            left: MapNodeChild::Subsector(0),
        };
        for x in [-5.0, 0.0, 5.0] {
            let order = visit_order(&[node], point(x, 0.0));
            assert!(order[&1] < order[&0]);
        }
    }

    #[test]
    fn leaves_are_visited_nearest_side_first() {
        let node = MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        };
        let east = visit_order(&[node], point(5.0, 0.0));
        assert!(east[&0] < east[&1]);
        let west = visit_order(&[node], point(-5.0, 0.0));
        assert!(west[&1] < west[&0]);
    }
}
