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
mod tests;
