use super::super::polygon::polygon_area;
use super::*;
use redlink_resources::{MapLinedef, MapNode, MapSeg};

fn line(start: usize, end: usize) -> MapLinedef {
    MapLinedef {
        start,
        end,
        front: None,
        back: None,
        flags: 0,
        special: 0,
        tag: 0,
    }
}

fn segment(
    start: usize,
    end: usize,
    linedef: Option<usize>,
    direction: u16,
) -> MapSeg {
    MapSeg { start, end, linedef, direction }
}

fn shared_line_vertices() -> [MapVertex; 4] {
    [
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 1.0 },
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 2.0 },
    ]
}

fn covered_area_after_carrier_snap(node: MapNode) -> f64 {
    let seed = vec![
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 0.0 },
        MapVertex { x: 10.0, y: 10.0 },
        MapVertex { x: 0.0, y: 10.0 },
    ];
    let right = clip_polygon_to_line(
        &seed,
        MapVertex { x: 0.0, y: 0.0 },
        10.0,
        2.0,
        true,
    );
    let left = clip_polygon_to_line(
        &seed,
        MapVertex { x: 10.0, y: 2.0 },
        -10.0,
        -2.0,
        true,
    );
    let right = clip_polygon_to_line(
        &right,
        MapVertex { x: f64::from(node.x), y: f64::from(node.y) },
        f64::from(node.dx),
        f64::from(node.dy),
        true,
    );
    let left = clip_polygon_to_line(
        &left,
        MapVertex { x: f64::from(node.x), y: f64::from(node.y) },
        f64::from(node.dx),
        f64::from(node.dy),
        false,
    );
    polygon_area(&right) + polygon_area(&left)
}

fn root_partition() -> MapNode {
    MapNode {
        x: 0,
        y: 0,
        dx: 10,
        dy: 1,
        right: MapNodeChild::Subsector(0),
        left: MapNodeChild::Subsector(1),
    }
}

#[test]
fn authored_carrier_repair_closes_the_plane_seam() {
    let vertices = shared_line_vertices();
    let lines = [line(2, 3)];
    let segs = [segment(0, 1, Some(0), 0), segment(1, 0, Some(0), 1)];
    let mut nodes = [root_partition()];
    let seed_area = 200.0;
    let before = covered_area_after_carrier_snap(nodes[0]);

    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);

    assert_eq!(before, 190.0);
    assert_eq!(covered_area_after_carrier_snap(nodes[0]), seed_area);
    assert_eq!((nodes[0].x, nodes[0].y), (0, 0));
    assert_eq!((nodes[0].dx, nodes[0].dy), (10, 2));
    let snapped = nodes[0];
    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);
    assert_eq!(nodes[0], snapped);
}

#[test]
fn ambiguous_carriers_leave_the_partition_unchanged() {
    let vertices = [
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 1.0 },
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 2.0 },
        MapVertex { x: 10.0, y: 1.0 },
    ];
    let lines = [line(2, 3), line(2, 4)];
    let segs = [segment(0, 1, Some(0), 0), segment(1, 0, Some(1), 1)];
    let original = root_partition();
    let mut nodes = [original];

    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);

    assert_eq!(nodes[0], original);
}

#[test]
fn minisegs_and_zero_length_segs_cannot_supply_a_carrier() {
    let vertices = shared_line_vertices();
    let lines = [line(2, 3)];
    let segs = [segment(0, 1, None, 0), segment(0, 0, Some(0), 1)];
    let original = root_partition();
    let mut nodes = [original];

    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);

    assert_eq!(nodes[0], original);
}

#[test]
fn fractional_vertices_keep_the_original_partition() {
    let vertices = [
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 1.5 },
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 2.0 },
    ];
    let lines = [line(2, 3)];
    let segs = [segment(0, 1, Some(0), 0)];
    let original = root_partition();
    let mut nodes = [original];

    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);

    assert_eq!(nodes[0], original);
}

#[test]
fn carrier_repair_preserves_the_partition_direction() {
    let vertices = [
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 10.0, y: 1.0 },
        MapVertex { x: 10.0, y: 2.0 },
        MapVertex { x: 0.0, y: 0.0 },
    ];
    let lines = [line(2, 3)];
    let segs = [segment(0, 1, Some(0), 1), segment(1, 0, Some(0), 0)];
    let mut nodes = [root_partition()];
    let original = nodes[0];

    repair_bsp_partitions(&mut nodes, &segs, &lines, &vertices);

    let dot = i64::from(original.dx) * i64::from(nodes[0].dx)
        + i64::from(original.dy) * i64::from(nodes[0].dy);
    assert!(dot > 0);
    assert_eq!((nodes[0].dx, nodes[0].dy), (10, 2));

    let right_probe = MapVertex { x: 5.0, y: 0.0 };
    let left_probe = MapVertex { x: 5.0, y: 2.0 };
    assert!(side(right_probe, MapVertex { x: 0.0, y: 0.0 }, 10.0, 1.0) > 0.0);
    assert!(side(right_probe, MapVertex { x: 10.0, y: 2.0 }, 10.0, 2.0) > 0.0);
    assert!(side(left_probe, MapVertex { x: 0.0, y: 0.0 }, 10.0, 1.0) < 0.0);
    assert!(side(left_probe, MapVertex { x: 10.0, y: 2.0 }, 10.0, 2.0) < 0.0);
}
