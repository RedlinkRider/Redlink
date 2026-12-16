//! The map's node tree: checking it and finding the subsector at a point.

use redlink_definitions::{MapNode, MapNodeChild};

use super::{MapPoint, RuntimeLookupError, RuntimeMapError, RuntimeNode};

pub(super) fn runtime_node(node: MapNode) -> RuntimeNode {
    RuntimeNode {
        origin: MapPoint { x: f64::from(node.x), y: f64::from(node.y) },
        direction: MapPoint { x: f64::from(node.dx), y: f64::from(node.dy) },
        right: node.right,
        left: node.left,
    }
}

/// Checks the node tree before any lookup walks it: the errors of
/// [`check_nodes`] first, then those of [`check_for_loops`].
pub(super) fn validate_bsp(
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
    check_nodes(nodes, subsector_count)?;
    check_for_loops(nodes)
}

/// Every partition has a direction and every child exists, checked node by
/// node, right child before left.
fn check_nodes(
    nodes: &[RuntimeNode],
    subsector_count: usize,
) -> Result<(), RuntimeMapError> {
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
    Ok(())
}

/// Where a depth-first walk of the tree is with a node.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    NotYet,
    Below,
    Done,
}

/// No node is reached again from below itself, walking depth-first from the
/// root, the last node.
fn check_for_loops(nodes: &[RuntimeNode]) -> Result<(), RuntimeMapError> {
    let missing = |index| RuntimeMapError::MissingBspChild {
        node: index,
        kind: "node",
        index,
    };
    let mut visits = vec![Visit::NotYet; nodes.len()];
    let mut stack = vec![(nodes.len() - 1, false)];
    while let Some((index, leaving)) = stack.pop() {
        let visit = visits.get_mut(index).ok_or_else(|| missing(index))?;
        if leaving {
            *visit = Visit::Done;
            continue;
        }
        match *visit {
            Visit::Below => {
                return Err(RuntimeMapError::BspCycle { node: index });
            }
            Visit::Done => continue,
            Visit::NotYet => *visit = Visit::Below,
        }
        stack.push((index, true));
        let node = nodes.get(index).ok_or_else(|| missing(index))?;
        for child in [node.right, node.left] {
            if let MapNodeChild::Node(child) = child {
                stack.push((child, false));
            }
        }
    }
    Ok(())
}

pub(super) fn point_subsector(
    nodes: &[RuntimeNode],
    subsector_count: usize,
    point: MapPoint,
) -> Result<usize, RuntimeLookupError> {
    if !point.is_finite() {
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
