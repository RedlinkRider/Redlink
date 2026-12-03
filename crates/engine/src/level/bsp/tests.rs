use super::*;

fn node(dx: i32, dy: i32, right: MapNodeChild, left: MapNodeChild) -> MapNode {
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
