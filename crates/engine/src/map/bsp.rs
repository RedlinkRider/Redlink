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
    let mut order = Vec::new();
    visit_child(nodes.as_slice(), MapNodeChild::Node(root), point, &mut order);
    order
}

fn visit_child(
    nodes: &[MapNode],
    child: MapNodeChild,
    point: (f64, f64),
    order: &mut Vec<usize>,
) {
    match child {
        MapNodeChild::Subsector(index) => order.push(index),
        MapNodeChild::Node(index) => {
            let Some(node) = nodes.get(index) else { return };
            let side = (point.0 - f64::from(node.x)) * f64::from(node.dy)
                - (point.1 - f64::from(node.y)) * f64::from(node.dx);
            // Positive is the partition's right-hand (front) side.
            let (near, far) = if side > 0.0 {
                (node.right, node.left)
            } else {
                (node.left, node.right)
            };
            visit_child(nodes, near, point, order);
            visit_child(nodes, far, point, order);
        }
    }
}
