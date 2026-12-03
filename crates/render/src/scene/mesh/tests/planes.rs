//! Floor and ceiling polygons and the sectors they belong to.

use super::*;

#[test]
fn subsector_sector_follows_the_first_resolvable_seg() {
    use redlink_resources::MapSeg;

    let side = |sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    };
    let sidedefs = [side(4), side(7)];
    let line = |front, back| MapLinedef {
        start: 0,
        end: 1,
        front,
        back,
        flags: 0,
        special: 0,
        tag: 0,
    };
    let lines = [line(Some(0), Some(1)), line(Some(1), None)];
    let seg =
        |linedef, direction| MapSeg { start: 0, end: 1, linedef, direction };

    assert_eq!(
        subsector_sector(
            &[seg(Some(0), 0), seg(Some(0), 0)],
            &lines,
            &sidedefs
        ),
        Some((4, false))
    );
    // Disagreeing segs keep the first sector and are reported as mixed.
    assert_eq!(
        subsector_sector(
            &[seg(Some(0), 1), seg(Some(0), 0)],
            &lines,
            &sidedefs
        ),
        Some((7, true))
    );
    // Segs without a usable side are skipped rather than deciding.
    assert_eq!(
        subsector_sector(
            &[seg(None, 0), seg(Some(1), 1), seg(Some(9), 0), seg(Some(1), 0)],
            &lines,
            &sidedefs
        ),
        Some((7, false))
    );
    assert_eq!(subsector_sector(&[seg(Some(1), 1)], &lines, &sidedefs), None);
}

#[test]
fn flat_planes_have_opposite_winding_and_world_aligned_uvs() {
    let flat_name = LumpName::parse("FLOOR0").unwrap();
    let polygon = [
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 64.0 },
        redlink_resources::MapVertex { x: 0.0, y: 64.0 },
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut materials = Vec::new();
    let mut batches = Vec::new();
    append_plane(
        &polygon,
        7,
        0,
        ScenePlane::floor(0),
        SceneMaterial { name: flat_name, kind: SceneMaterialKind::Flat },
        SurfaceKind::Plane,
        &mut vertices,
        &mut indices,
        &mut materials,
        &mut batches,
    )
    .unwrap();
    append_plane(
        &polygon,
        7,
        128,
        ScenePlane::ceiling(0),
        SceneMaterial { name: flat_name, kind: SceneMaterialKind::Flat },
        SurfaceKind::Plane,
        &mut vertices,
        &mut indices,
        &mut materials,
        &mut batches,
    )
    .unwrap();

    let floor_normal = (vertices[1].position - vertices[0].position)
        .cross(vertices[2].position - vertices[0].position);
    let ceiling_normal = (vertices[6].position - vertices[4].position)
        .cross(vertices[5].position - vertices[4].position);
    assert!(floor_normal.y > 0.0);
    assert!(ceiling_normal.y < 0.0);
    assert_eq!(vertices[2].uv, [1.0, -1.0]);
    assert_eq!(indices.len(), 12);
    assert!(vertices.iter().all(|vertex| {
        vertex.light == VertexLight { sector: 0, surface: SurfaceKind::Plane }
    }));
    assert!(
        vertices
            .iter()
            .all(|vertex| vertex.owner == SurfaceOwner::Subsector(7))
    );
    assert_eq!(
        materials,
        [SceneMaterial { name: flat_name, kind: SceneMaterialKind::Flat }]
    );
}

#[test]
fn subsector_polygon_requires_a_closed_seg_chain() {
    use redlink_resources::MapSeg;

    let vertices = [
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 0.0, y: 64.0 },
        redlink_resources::MapVertex { x: 64.0, y: 64.0 },
        redlink_resources::MapVertex { x: 64.0, y: 32.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
    ];
    let edges = [
        MapSeg { start: 0, end: 1, linedef: Some(0), direction: 0 },
        MapSeg { start: 1, end: 2, linedef: Some(1), direction: 0 },
        MapSeg { start: 2, end: 3, linedef: Some(2), direction: 0 },
        MapSeg { start: 3, end: 0, linedef: Some(3), direction: 0 },
    ];

    let polygon =
        super::super::geometry::subsector_polygon(&edges, &vertices).unwrap();
    assert_eq!(polygon, [vertices[0], vertices[1], vertices[2], vertices[3]]);
}

#[test]
fn subsector_polygon_does_not_bridge_partition_gaps() {
    use redlink_resources::MapSeg;

    let vertices = [
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 0.0, y: 64.0 },
        redlink_resources::MapVertex { x: 64.0, y: 64.0 },
        redlink_resources::MapVertex { x: 64.0, y: 32.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
    ];
    let edges = [
        MapSeg { start: 0, end: 1, linedef: Some(0), direction: 0 },
        MapSeg { start: 1, end: 2, linedef: Some(1), direction: 0 },
        MapSeg { start: 3, end: 4, linedef: Some(2), direction: 0 },
        MapSeg { start: 4, end: 0, linedef: Some(3), direction: 0 },
    ];

    assert!(
        super::super::geometry::subsector_polygon(&edges, &vertices).is_none()
    );
}
