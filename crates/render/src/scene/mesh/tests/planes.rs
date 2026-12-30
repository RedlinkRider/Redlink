//! Floor and ceiling polygons and the sectors they belong to.

use super::*;

#[test]
fn flat_planes_have_opposite_winding_and_world_aligned_uvs() {
    let flat_name = LumpName::parse("FLOOR0").unwrap();
    let polygon = [
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 64.0 },
        redlink_resources::MapVertex { x: 0.0, y: 64.0 },
    ];
    let drawn = |initial_height, plane| DrawnPlane {
        subsector: 7,
        initial_height,
        height: unlimited(plane),
        material: SceneMaterial {
            name: flat_name,
            kind: SceneMaterialKind::Flat,
        },
        surface: SurfaceKind::Plane,
        own_sky: None,
        scroll: TextureScroll::default(),
        light_sector: 0,
        colormap: None,
    };
    let mut mesh = MeshBuffers::default();
    append_plane(&polygon, &drawn(0, ScenePlane::floor(0)), &mut mesh).unwrap();
    append_plane(&polygon, &drawn(128, ScenePlane::ceiling(0)), &mut mesh)
        .unwrap();

    let MeshBuffers { vertices, indices, materials, .. } = mesh;
    let floor_normal = (vertices[1].position - vertices[0].position)
        .cross(vertices[2].position - vertices[0].position);
    let ceiling_normal = (vertices[6].position - vertices[4].position)
        .cross(vertices[5].position - vertices[4].position);
    assert!(floor_normal.y > 0.0);
    assert!(ceiling_normal.y < 0.0);
    assert_eq!(vertices[2].uv, [1.0, -1.0]);
    assert_eq!(indices.len(), 12);
    assert!(vertices.iter().all(|vertex| {
        vertex.light
            == VertexLight {
                sector: 0,
                colormap: None,
                surface: SurfaceKind::Plane,
            }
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
        super::super::leaves::subsector_polygon(&edges, &vertices).unwrap();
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
        super::super::leaves::subsector_polygon(&edges, &vertices).is_none()
    );
}

#[test]
fn self_referencing_leaf_draws_the_rooms_floor_and_ceiling() {
    // A convex leaf with only a self-referencing line as its explicit seg.
    // The four outer BSP partitions bound the room and the last inner
    // partition splits the two sides of the self-referencing line.
    let vertexes: Vec<_> =
        [[0_i16, 0], [0, 64], [64, 64], [64, 0], [32, 0], [32, 64]]
            .into_iter()
            .flatten()
            .flat_map(i16::to_le_bytes)
            .collect();
    let linedefs: Vec<_> = [
        [0_u16, 1, 0, 0, 0, 0, u16::MAX],
        [1, 2, 0, 0, 0, 0, u16::MAX],
        [2, 3, 0, 0, 0, 0, u16::MAX],
        [3, 0, 0, 0, 0, 0, u16::MAX],
        [4, 5, 4, 0, 0, 1, 1],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let segs: Vec<_> = [
        [4_u16, 5, 0, 4, 0, 0],
        [5, 4, 0, 4, 1, 0],
        [0, 1, 0, 0, 0, 0],
        [1, 2, 0, 1, 0, 0],
        [2, 3, 0, 2, 0, 0],
        [3, 0, 0, 3, 0, 0],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let subsectors: Vec<_> = (0_u16..6)
        .flat_map(|seg| [1_u16, seg])
        .flat_map(u16::to_le_bytes)
        .collect();
    let nodes: Vec<_> = [
        [32_i16, 0, 0, 64, -32768, -32767],
        [0, 0, 0, 64, 0, -32766],
        [0, 64, 64, 0, 1, -32765],
        [64, 64, 0, -64, 2, -32764],
        [64, 0, -64, 0, 3, -32763],
    ]
    .into_iter()
    .flat_map(|[x, y, dx, dy, right, left]| {
        [x, y, dx, dy].into_iter().chain([0; 8]).chain([right, left])
    })
    .flat_map(i16::to_le_bytes)
    .collect();
    let mut sidedefs = [0; 60];
    sidedefs[58] = 1;
    let mut sectors = [0_u8; 52];
    sectors[2..4].copy_from_slice(&128_i16.to_le_bytes());
    sectors[4..12].copy_from_slice(b"ROOMFLAT");
    sectors[12..20].copy_from_slice(b"ROOMFLAT");
    sectors[26..28].copy_from_slice(&25_i16.to_le_bytes());
    sectors[28..30].copy_from_slice(&81_i16.to_le_bytes());
    sectors[30..38].copy_from_slice(b"TRIMFLAT");
    sectors[38..46].copy_from_slice(b"TRIMFLAT");
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedefs),
        ("VERTEXES", &vertexes),
        ("SEGS", &segs),
        ("SSECTORS", &subsectors),
        ("NODES", &nodes),
        ("SECTORS", &sectors),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("planes.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let scene = build_map_scene(
        &store.decode_map(id).unwrap(),
        &WallTextureCatalog::default(),
        &flat_catalog(&["ROOMFLAT", "TRIMFLAT"]),
        &TextureRules::classic(),
        &SurfaceTraits {
            changing_planes: [ScenePlane::floor(0), ScenePlane::ceiling(0)]
                .into(),
            borrowed_lights: [(ScenePlane::ceiling(0), 1)].into(),
            ..SurfaceTraits::default()
        },
    )
    .unwrap();
    for index in 0..2 {
        let planes: BTreeSet<_> = scene
            .vertices
            .iter()
            .filter(|vertex| vertex.owner == SurfaceOwner::Subsector(index))
            .map(|vertex| {
                (vertex.height.plane.height_index(), vertex.position.y as i32)
            })
            .collect();
        assert_eq!(planes, BTreeSet::from([(0, 0), (1, 128)]));
        // The ceiling is drawn in the light it borrows, the floor in its own.
        for vertex in &scene.vertices {
            let borrows = vertex.height.plane.kind == PlaneKind::Ceiling;
            assert_eq!(vertex.light.sector, usize::from(borrows));
        }
    }
    let changing: Vec<_> =
        scene.plane_batches.iter().map(|changing| changing.plane).collect();
    assert_eq!(changing, [ScenePlane::floor(0), ScenePlane::ceiling(0)]);
}
