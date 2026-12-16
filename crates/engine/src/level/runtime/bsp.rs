//! The map's node tree: checking it and finding the subsector at a point.

use redlink_resources::{MapNode, MapNodeChild};

use super::{MapPoint, RuntimeLookupError, RuntimeMapError, RuntimeNode};

pub(super) fn runtime_node(node: MapNode) -> RuntimeNode {
    RuntimeNode {
        origin: MapPoint { x: f64::from(node.x), y: f64::from(node.y) },
        direction: MapPoint { x: f64::from(node.dx), y: f64::from(node.dy) },
        right: node.right,
        left: node.left,
    }
}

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
