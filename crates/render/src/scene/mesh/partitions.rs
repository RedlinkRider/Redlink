//! The partitions of a map's BSP: repairing rounded ones and cutting the map
//! into the cell of each leaf.

use std::collections::HashMap;

use redlink_resources::{MapLinedef, MapNode, MapNodeChild, MapSeg, MapVertex};

use super::polygon::{clip_polygon_to_line, side};

/// Maximum offset allowed when a partition's rounded SEG endpoints identify
/// their authored linedef carrier.
const MAX_CARRIER_OFFSET: f64 = 1.42;

/// Maps one rounded SEG endpoint and its canonical direction to the authored
/// linedef that generated it. Conflicting carriers are deliberately ambiguous.
type CarrierKey = (i64, i64, i64, i64);

/// Replaces a rounded partition with an authored linedef only when a SEG
/// endpoint and direction identify one unambiguous carrier.
pub(super) fn repair_bsp_partitions(
    nodes: &mut [MapNode],
    segs: &[MapSeg],
    lines: &[MapLinedef],
    vertices: &[MapVertex],
) {
    let mut support = HashMap::<CarrierKey, Option<usize>>::new();
    for seg in segs {
        let Some(line_index) = seg.linedef.filter(|index| *index < lines.len())
        else {
            // Minisegs have no authored carrier.
            continue;
        };
        let (Some(start), Some(end)) =
            (vertices.get(seg.start), vertices.get(seg.end))
        else {
            continue;
        };
        let (Some(start), Some(end)) =
            (integer_point(*start), integer_point(*end))
        else {
            // Preserve fractional vertices for formats with different node
            // semantics; the exact carrier index is for classic Doom data.
            continue;
        };
        let Some(direction) =
            canonical_direction(end.0 - start.0, end.1 - start.1)
        else {
            continue;
        };
        for point in [start, end] {
            let key = (point.0, point.1, direction.0, direction.1);
            support
                .entry(key)
                .and_modify(|carrier| {
                    if carrier.is_some_and(|existing| existing != line_index) {
                        *carrier = None;
                    }
                })
                .or_insert(Some(line_index));
        }
    }

    for node in nodes {
        let Some(direction) =
            canonical_direction(i64::from(node.dx), i64::from(node.dy))
        else {
            continue;
        };
        let start = (i64::from(node.x), i64::from(node.y));
        let end = (start.0 + i64::from(node.dx), start.1 + i64::from(node.dy));
        let keys = [
            (start.0, start.1, direction.0, direction.1),
            (end.0, end.1, direction.0, direction.1),
        ];
        let mut carrier = None;
        let mut ambiguous = false;
        for key in keys {
            match support.get(&key) {
                Some(Some(line_index)) => {
                    if carrier.is_some_and(|existing| existing != *line_index) {
                        ambiguous = true;
                    }
                    carrier = Some(*line_index);
                }
                Some(None) => ambiguous = true,
                None => {}
            }
        }
        let Some(line_index) = carrier.filter(|_| !ambiguous) else {
            continue;
        };
        let Some(line) = lines.get(line_index).copied() else {
            continue;
        };
        let (Some(carrier_start), Some(carrier_end)) = (
            vertices.get(line.start).copied(),
            vertices.get(line.end).copied(),
        ) else {
            continue;
        };
        let (Some(carrier_start_i), Some(carrier_end_i)) =
            (integer_point(carrier_start), integer_point(carrier_end))
        else {
            continue;
        };
        let carrier_dx = carrier_end_i.0 - carrier_start_i.0;
        let carrier_dy = carrier_end_i.1 - carrier_start_i.1;
        let carrier_length = (carrier_dx as f64).hypot(carrier_dy as f64);
        let node_length = f64::from(node.dx).hypot(f64::from(node.dy));
        if carrier_length == 0.0 || node_length == 0.0 {
            continue;
        }
        let dot = f64::from(node.dx) * carrier_dx as f64
            + f64::from(node.dy) * carrier_dy as f64;
        let alignment = dot.abs() / (node_length * carrier_length);
        if alignment < 0.98 {
            continue;
        }
        let carrier_origin = MapVertex {
            x: carrier_start_i.0 as f64,
            y: carrier_start_i.1 as f64,
        };
        let distance = |point: (i64, i64)| {
            side(
                MapVertex { x: point.0 as f64, y: point.1 as f64 },
                carrier_origin,
                carrier_dx as f64,
                carrier_dy as f64,
            )
            .abs()
                / carrier_length
        };
        let start_distance = distance(start);
        let end_distance = distance(end);
        if start_distance > MAX_CARRIER_OFFSET
            || end_distance > MAX_CARRIER_OFFSET
            || (start_distance == 0.0 && end_distance == 0.0)
        {
            continue;
        }

        let sign = if dot >= 0.0 { 1 } else { -1 };
        let Some(x) = i32::try_from(carrier_start_i.0).ok() else {
            continue;
        };
        let Some(y) = i32::try_from(carrier_start_i.1).ok() else {
            continue;
        };
        let Some(dx) = i32::try_from(carrier_dx * sign).ok() else {
            continue;
        };
        let Some(dy) = i32::try_from(carrier_dy * sign).ok() else {
            continue;
        };
        node.x = x;
        node.y = y;
        node.dx = dx;
        node.dy = dy;
    }
}

/// Returns integer map coordinates only when a point is exactly integral.
fn integer_point(point: MapVertex) -> Option<(i64, i64)> {
    fn integer(value: f64) -> Option<i64> {
        (value.is_finite()
            && value.fract() == 0.0
            && value >= f64::from(i32::MIN)
            && value <= f64::from(i32::MAX))
        .then_some(value as i64)
    }

    Some((integer(point.x)?, integer(point.y)?))
}

/// Returns an undirected, GCD-reduced direction for integer map coordinates.
fn canonical_direction(dx: i64, dy: i64) -> Option<(i64, i64)> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let (mut x, mut y) = (dx.unsigned_abs(), dy.unsigned_abs());
    while y != 0 {
        (x, y) = (y, x % y);
    }
    let divisor = i64::try_from(x).ok()?;
    let (mut dx, mut dy) = (dx / divisor, dy / divisor);
    if dx < 0 || (dx == 0 && dy < 0) {
        dx = -dx;
        dy = -dy;
    }
    Some((dx, dy))
}

/// Assigns every reachable leaf the part of `polygon` its partitions leave.
///
/// Decoded BSP data is untrusted: it may be arbitrarily deep or reference a
/// node from its own subtree. Traversal therefore uses an explicit stack and
/// splits each node at most once, so it always terminates within the node
/// count.
pub(super) fn split_bsp_cells(
    nodes: &[MapNode],
    root: MapNodeChild,
    polygon: Vec<MapVertex>,
    polygons: &mut [Option<Vec<MapVertex>>],
) {
    let mut split = vec![false; nodes.len()];
    let mut pending = vec![(root, polygon)];
    while let Some((child, polygon)) = pending.pop() {
        match child {
            MapNodeChild::Subsector(index) => {
                if let Some(cell) = polygons.get_mut(index) {
                    *cell = Some(polygon);
                }
            }
            MapNodeChild::Node(index) => {
                let (Some(node), Some(already_split)) =
                    (nodes.get(index).copied(), split.get_mut(index))
                else {
                    continue;
                };
                if std::mem::replace(already_split, true) {
                    continue;
                }
                let right = clip_polygon(&polygon, node, true);
                let left = clip_polygon(&polygon, node, false);
                // The right subtree is popped, and so assigned, first.
                pending.push((node.left, left));
                pending.push((node.right, right));
            }
        }
    }
}

fn clip_polygon(
    polygon: &[MapVertex],
    node: MapNode,
    positive: bool,
) -> Vec<MapVertex> {
    clip_polygon_to_line(
        polygon,
        MapVertex { x: f64::from(node.x), y: f64::from(node.y) },
        f64::from(node.dx),
        f64::from(node.dy),
        positive,
    )
}

#[cfg(test)]
mod tests {
    use super::super::polygon::polygon_area;
    use super::*;

    #[test]
    fn clipping_keeps_boundary_order_for_later_partitions() {
        let polygon = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let first = MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        };
        let second = MapNode {
            x: 0,
            y: 0,
            dx: -1,
            dy: 0,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        };

        let clipped =
            clip_polygon(&clip_polygon(&polygon, first, true), second, true);

        assert_eq!(
            clipped,
            [
                MapVertex { x: 1.0, y: 0.0 },
                MapVertex { x: 1.0, y: 1.0 },
                MapVertex { x: 0.0, y: 1.0 },
                MapVertex { x: 0.0, y: 0.0 },
            ]
        );
        assert!(polygon_area(&clipped) > 0.01);
    }

    #[test]
    fn cyclic_bsp_nodes_terminate_and_keep_reachable_leaves() {
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        // Node 1 is the root; node 0 references both itself and the root.
        let nodes = [
            MapNode {
                x: 0,
                y: 0,
                dx: 1,
                dy: 0,
                right: MapNodeChild::Node(0),
                left: MapNodeChild::Node(1),
            },
            MapNode {
                x: 0,
                y: 0,
                dx: 0,
                dy: 1,
                right: MapNodeChild::Subsector(0),
                left: MapNodeChild::Node(0),
            },
        ];
        let mut polygons = vec![None];

        split_bsp_cells(&nodes, MapNodeChild::Node(1), seed, &mut polygons);

        let right = polygons[0].as_deref().unwrap();
        assert!(right.iter().all(|point| point.x >= 0.0));
        assert_eq!(polygon_area(right), 4.0);
    }

    #[test]
    fn deep_bsp_chains_do_not_exhaust_the_call_stack() {
        // A degenerate tree: every node keeps its right side as a leaf and
        // descends left, deeper than recursion on a test thread could go.
        let depth = 200_000;
        let nodes: Vec<_> = (0..depth)
            .map(|index| MapNode {
                x: 0,
                y: 0,
                dx: 0,
                dy: 1,
                right: MapNodeChild::Subsector(1),
                left: match index {
                    0 => MapNodeChild::Subsector(0),
                    _ => MapNodeChild::Node(index - 1),
                },
            })
            .collect();
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let mut polygons = vec![None, None];

        split_bsp_cells(
            &nodes,
            MapNodeChild::Node(depth - 1),
            seed,
            &mut polygons,
        );

        let innermost = polygons[0].as_deref().unwrap();
        assert!(innermost.iter().all(|point| point.x <= 0.0));
    }

    #[test]
    fn bsp_split_produces_disjoint_child_cells() {
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let nodes = [MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        }];
        let mut polygons = vec![None, None];

        split_bsp_cells(&nodes, MapNodeChild::Node(0), seed, &mut polygons);

        let right = polygons[0].as_deref().unwrap();
        let left = polygons[1].as_deref().unwrap();
        assert!(right.iter().all(|point| point.x >= 0.0));
        assert!(left.iter().all(|point| point.x <= 0.0));
        assert_eq!(polygon_area(right) + polygon_area(left), 8.0);
    }
}

#[cfg(test)]
#[path = "tests/carriers.rs"]
mod carrier_tests;
