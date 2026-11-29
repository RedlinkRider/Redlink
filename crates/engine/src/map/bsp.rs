use redlink_resources::{DecodedMap, MapNode, MapNodeChild};

/// Returns subsectors in near-to-far BSP order for a map-space point.
///
/// This is intentionally independent of rendering. The visibility system can
/// later use this ordering for portal clipping and front-to-back submission.
pub(crate) fn subsector_order(
    map: &DecodedMap,
    point: (f64, f64),
) -> Vec<usize> {
    let nodes: Vec<_> = map.nodes().collect();
    let Some(root) = nodes.len().checked_sub(1) else {
        return (0..map.subsectors().len()).collect();
    };
    order_from(&nodes, MapNodeChild::Node(root), point)
}

/// Orders the leaves reachable from `root`, nearest first.
///
/// Decoded BSP data is untrusted: it may be arbitrarily deep or reference a
/// node from its own subtree. Traversal therefore uses an explicit stack and
/// descends through each node at most once.
fn order_from(
    nodes: &[MapNode],
    root: MapNodeChild,
    point: (f64, f64),
) -> Vec<usize> {
    let mut order = Vec::new();
    let mut entered = vec![false; nodes.len()];
    let mut pending = vec![root];
    while let Some(child) = pending.pop() {
        match child {
            MapNodeChild::Subsector(index) => order.push(index),
            MapNodeChild::Node(index) => {
                let (Some(node), Some(already_entered)) =
                    (nodes.get(index), entered.get_mut(index))
                else {
                    continue;
                };
                if std::mem::replace(already_entered, true) {
                    continue;
                }
                let side = (point.0 - f64::from(node.x)) * f64::from(node.dy)
                    - (point.1 - f64::from(node.y)) * f64::from(node.dx);
                // Positive is the partition's right-hand (front) side.
                let (near, far) = if side > 0.0 {
                    (node.right, node.left)
                } else {
                    (node.left, node.right)
                };
                pending.push(far);
                pending.push(near);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(
        dx: i32,
        dy: i32,
        right: MapNodeChild,
        left: MapNodeChild,
    ) -> MapNode {
        MapNode { x: 0, y: 0, dx, dy, right, left }
    }

    #[test]
    fn leaves_are_ordered_nearest_first_from_either_side() {
        // The root partition points north; node 0 splits its east side.
        let nodes = [
            node(1, 0, MapNodeChild::Subsector(0), MapNodeChild::Subsector(1)),
            node(0, 1, MapNodeChild::Node(0), MapNodeChild::Subsector(2)),
        ];
        let root = MapNodeChild::Node(1);
        // East and south of both partitions: subsector 0 contains the point.
        assert_eq!(order_from(&nodes, root, (5.0, -5.0)), [0, 1, 2]);
        assert_eq!(order_from(&nodes, root, (5.0, 5.0)), [1, 0, 2]);
        // West of the root partition the far side is visited last.
        assert_eq!(order_from(&nodes, root, (-5.0, -5.0)), [2, 0, 1]);
    }

    #[test]
    fn cyclic_nodes_terminate() {
        let nodes = [
            node(1, 0, MapNodeChild::Node(1), MapNodeChild::Node(0)),
            node(0, 1, MapNodeChild::Subsector(0), MapNodeChild::Node(0)),
        ];
        assert_eq!(order_from(&nodes, MapNodeChild::Node(1), (5.0, 5.0)), [0]);
    }
}
