//! Whole-map fixtures for floor and ceiling polygons of BSP leaves.

use super::*;

/// Marks a node, not a subsector, as the child of a partition.
const NODE: u16 = 0x4000;

/// A classic Doom map assembled from typed records.
struct MapFixture {
    vertices: &'static [[i16; 2]],
    /// Start, end and sidedef per side; the front side faces right.
    lines: &'static [(u16, u16, u16, Option<u16>)],
    /// Sector of each sidedef.
    sides: &'static [u16],
    /// Start, end, linedef and direction.
    segs: &'static [[u16; 4]],
    /// Seg count and first seg.
    subsectors: &'static [[u16; 2]],
    /// Partition origin and direction with right and left child: a subsector,
    /// or a node as `NODE | index`.
    nodes: &'static [([i16; 4], u16, u16)],
    /// Floor and ceiling height.
    sectors: &'static [[i16; 2]],
}

impl MapFixture {
    fn scene(&self) -> MapScene {
        self.scene_with(&WallTextureCatalog::default(), BTreeMap::new())
    }

    /// The scene with `WALLA` in the middle of every side, if `textures` has
    /// it.
    fn scene_with(
        &self,
        textures: &WallTextureCatalog,
        translucent: BTreeMap<usize, Option<LumpName>>,
    ) -> MapScene {
        let vertices: Vec<_> = self
            .vertices
            .iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let linedefs: Vec<_> = self
            .lines
            .iter()
            .flat_map(|&(start, end, front, back)| {
                let flags = back.map_or(0, |_| TWO_SIDED as u16);
                [start, end, flags, 0, 0, front, back.unwrap_or(u16::MAX)]
            })
            .flat_map(u16::to_le_bytes)
            .collect();
        let sidedefs: Vec<_> = self
            .sides
            .iter()
            .flat_map(|sector| {
                let mut side = [0_u8; 30];
                side[20..25].copy_from_slice(b"WALLA");
                side[28..].copy_from_slice(&sector.to_le_bytes());
                side
            })
            .collect();
        let segs: Vec<_> = self
            .segs
            .iter()
            .flat_map(|&[start, end, line, direction]| {
                [start, end, 0, line, direction, 0]
            })
            .flat_map(u16::to_le_bytes)
            .collect();
        let subsectors: Vec<_> = self
            .subsectors
            .iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let nodes: Vec<_> = self
            .nodes
            .iter()
            .flat_map(|&(partition, right, left)| {
                let children = [right, left].map(|child| match child & NODE {
                    0 => child | 0x8000,
                    _ => child & !NODE,
                });
                partition
                    .into_iter()
                    .chain([0; 8])
                    .flat_map(i16::to_le_bytes)
                    .chain(children.into_iter().flat_map(u16::to_le_bytes))
            })
            .collect();
        let sectors: Vec<_> = self
            .sectors
            .iter()
            .flat_map(|&[floor, ceiling]| {
                let mut sector = [0_u8; 26];
                sector[..2].copy_from_slice(&floor.to_le_bytes());
                sector[2..4].copy_from_slice(&ceiling.to_le_bytes());
                sector[4..12].copy_from_slice(b"ROOMFLAT");
                sector[12..20].copy_from_slice(b"ROOMFLAT");
                sector[20..22].copy_from_slice(&160_i16.to_le_bytes());
                sector
            })
            .collect();
        let bytes = wad(&[
            ("MAP01", b""),
            ("THINGS", b""),
            ("LINEDEFS", &linedefs),
            ("SIDEDEFS", &sidedefs),
            ("VERTEXES", &vertices),
            ("SEGS", &segs),
            ("SSECTORS", &subsectors),
            ("NODES", &nodes),
            ("SECTORS", &sectors),
            ("REJECT", b""),
            ("BLOCKMAP", b""),
        ]);
        let mut store = ResourceStore::new();
        store.mount_wad_bytes("leaves.wad", bytes).unwrap();
        let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
        build_map_scene(
            &store.decode_map(id).unwrap(),
            textures,
            &flat_catalog(&["ROOMFLAT"]),
            &TextureRules::classic(),
            &SurfaceTraits { translucent, ..SurfaceTraits::default() },
        )
        .unwrap()
    }
}

/// Map-space corners and height of one leaf's own plane, in emitted order.
fn leaf_plane(
    scene: &MapScene,
    subsector: usize,
    kind: PlaneKind,
) -> (Vec<[f32; 2]>, f32) {
    let vertices: Vec<_> = scene
        .vertices
        .iter()
        .filter(|vertex| {
            vertex.owner == SurfaceOwner::Subsector(subsector)
                && vertex.height.plane.kind == kind
                && vertex.height.limit == HeightLimit::None
        })
        .collect();
    let height = vertices.first().map_or(f32::NAN, |vertex| vertex.position.y);
    assert!(vertices.iter().all(|vertex| vertex.position.y == height));
    let corners = vertices
        .iter()
        .map(|vertex| [vertex.position.x, -vertex.position.z])
        .collect();
    (corners, height)
}

fn sorted(mut corners: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
    corners
}

fn area(corners: &[[f32; 2]]) -> f32 {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f32>()
        .abs()
        / 2.0
}

/// A 128 by 64 room split by a two-sided line at x = 64 into two sectors.
/// Each leaf's segs form a closed chain around it.
const CLOSED_CHAINS: MapFixture = MapFixture {
    vertices: &[[0, 0], [0, 64], [64, 64], [64, 0], [128, 64], [128, 0]],
    lines: &[
        (0, 1, 0, None),
        (1, 2, 1, None),
        (2, 4, 2, None),
        (4, 5, 3, None),
        (5, 3, 4, None),
        (3, 0, 5, None),
        (3, 2, 6, Some(7)),
    ],
    sides: &[0, 0, 1, 1, 1, 0, 1, 0],
    segs: &[
        [0, 1, 0, 0],
        [1, 2, 1, 0],
        [2, 3, 6, 1],
        [3, 0, 5, 0],
        [3, 2, 6, 0],
        [2, 4, 2, 0],
        [4, 5, 3, 0],
        [5, 3, 4, 0],
    ],
    subsectors: &[[4, 0], [4, 4]],
    nodes: &[([64, 0, 0, 64], 1, 0)],
    sectors: &[[0, 128], [24, 96]],
};

#[test]
fn closed_seg_chains_become_their_leaf_planes() {
    let scene = CLOSED_CHAINS.scene();

    let diagnostics = &scene.diagnostics;
    assert_eq!(diagnostics.subsectors_total, 2);
    assert_eq!(diagnostics.closed_seg_chains, 2);
    assert_eq!(diagnostics.valid_plane_polygons, 2);
    assert!(diagnostics.rejected_bsp_cell_indices.is_empty());
    assert!(diagnostics.invalid_plane_polygon_indices.is_empty());
    for (subsector, min_x, [floor, ceiling]) in
        [(0, 0.0, [0.0, 128.0]), (1, 64.0, [24.0, 96.0])]
    {
        let max_x = min_x + 64.0;
        let chain =
            vec![[min_x, 0.0], [min_x, 64.0], [max_x, 0.0], [max_x, 64.0]];
        let (corners, height) = leaf_plane(&scene, subsector, PlaneKind::Floor);
        assert_eq!(sorted(corners), chain);
        assert_eq!(height, floor);
        let (corners, height) =
            leaf_plane(&scene, subsector, PlaneKind::Ceiling);
        assert_eq!(sorted(corners), chain);
        assert_eq!(height, ceiling);
    }
}

/// A 128 by 64 room split along its diagonal by a partition with no line.
/// Each leaf has only the two wall segs of its triangle, so the third edge
/// exists only as the BSP partition.
const OPEN_LEAVES: MapFixture = MapFixture {
    vertices: &[[0, 0], [0, 64], [128, 64], [128, 0]],
    lines: &[
        (0, 1, 0, None),
        (1, 2, 1, None),
        (2, 3, 2, None),
        (3, 0, 3, None),
    ],
    sides: &[0, 0, 0, 0],
    segs: &[[0, 1, 0, 0], [1, 2, 1, 0], [2, 3, 2, 0], [3, 0, 3, 0]],
    subsectors: &[[2, 0], [2, 2]],
    nodes: &[([0, 0, 128, 64], 1, 0)],
    sectors: &[[0, 128]],
};

#[test]
fn open_leaves_are_reconstructed_from_partitions_and_seg_half_planes() {
    let scene = OPEN_LEAVES.scene();

    let diagnostics = &scene.diagnostics;
    assert_eq!(diagnostics.closed_seg_chains, 0);
    assert_eq!(diagnostics.bounded_bsp_cells, 2);
    assert_eq!(diagnostics.valid_plane_polygons, 2);
    let (left, _) = leaf_plane(&scene, 0, PlaneKind::Floor);
    let (right, _) = leaf_plane(&scene, 1, PlaneKind::Floor);
    assert_eq!(sorted(left.clone()), [[0.0, 0.0], [0.0, 64.0], [128.0, 64.0]]);
    assert_eq!(
        sorted(right.clone()),
        [[0.0, 0.0], [128.0, 0.0], [128.0, 64.0]]
    );
    // The two cells tile the room without overlap.
    assert_eq!(area(&left) + area(&right), 128.0 * 64.0);
}

/// The diagonal room without the SEG of its right wall: only the line still
/// bounds the lower leaf there.
const LEAF_MISSING_A_SEG: MapFixture = MapFixture {
    segs: &[[0, 1, 0, 0], [1, 2, 1, 0], [3, 0, 3, 0]],
    subsectors: &[[2, 0], [1, 2]],
    ..OPEN_LEAVES
};

#[test]
fn a_leaf_the_nodes_leave_open_ends_at_the_lines_of_its_sector() {
    let scene = LEAF_MISSING_A_SEG.scene();

    assert!(scene.diagnostics.rejected_bsp_cell_indices.is_empty());
    assert_eq!(floor_areas(&scene, 1), [(0, 128.0 * 32.0)]);
    // No surface reaches past the room.
    assert!(scene.vertices.iter().all(|vertex| {
        (0.0..=128.0).contains(&vertex.position.x)
            && (0.0..=64.0).contains(&-vertex.position.z)
    }));
}

/// The diagonal room without its right wall: the lower leaf is open to the
/// void there.
const UNBOUNDED_LEAF: MapFixture = MapFixture {
    lines: &[(0, 1, 0, None), (1, 2, 1, None), (3, 0, 3, None)],
    segs: &[[0, 1, 0, 0], [1, 2, 1, 0], [3, 0, 2, 0]],
    ..LEAF_MISSING_A_SEG
};

#[test]
fn unbounded_leaves_are_rejected_without_void_slabs() {
    let scene = UNBOUNDED_LEAF.scene();

    let diagnostics = &scene.diagnostics;
    assert_eq!(diagnostics.bounded_bsp_cells, 1);
    assert_eq!(diagnostics.rejected_bsp_cell_indices, [1]);
    assert!(
        scene
            .vertices
            .iter()
            .all(|vertex| vertex.owner != SurfaceOwner::Subsector(1))
    );
    // No surface reaches past the authored map into the void.
    assert!(scene.vertices.iter().all(|vertex| {
        (0.0..=128.0).contains(&vertex.position.x)
            && (0.0..=64.0).contains(&-vertex.position.z)
    }));
    let (bounded, _) = leaf_plane(&scene, 0, PlaneKind::Floor);
    assert_eq!(area(&bounded), 128.0 * 32.0);
}

/// The diagonal room as one leaf, closed by its own segs, with no nodes.
const NODELESS: MapFixture = MapFixture {
    segs: &[[0, 1, 0, 0], [1, 2, 1, 0], [2, 3, 2, 0], [3, 0, 3, 0]],
    subsectors: &[[4, 0]],
    nodes: &[],
    ..OPEN_LEAVES
};

#[test]
fn a_map_without_nodes_draws_its_only_leaf() {
    let scene = NODELESS.scene();

    assert!(scene.diagnostics.rejected_bsp_cell_indices.is_empty());
    let (floor, height) = leaf_plane(&scene, 0, PlaneKind::Floor);
    assert_eq!(height, 0.0);
    assert_eq!(area(&floor), 128.0 * 64.0);
}

/// A 128 by 64 room with a lower sector west of x = 16. The partition runs at
/// x = 64 instead, so the line between the sectors cuts the western leaf.
const CUT_SHORT: MapFixture = MapFixture {
    vertices: &[
        [0, 0],
        [0, 64],
        [128, 64],
        [128, 0],
        [16, 0],
        [16, 64],
        [64, 0],
        [64, 64],
    ],
    lines: &[
        (0, 1, 0, None),
        (1, 5, 0, None),
        (5, 2, 1, None),
        (2, 3, 1, None),
        (3, 4, 1, None),
        (4, 0, 0, None),
        (4, 5, 1, Some(0)),
    ],
    sides: &[0, 1],
    segs: &[
        [0, 1, 0, 0],
        [1, 5, 1, 0],
        [5, 4, 6, 1],
        [4, 0, 5, 0],
        [7, 2, 2, 0],
        [2, 3, 3, 0],
        [3, 6, 4, 0],
        [4, 5, 6, 0],
    ],
    subsectors: &[[4, 0], [4, 4]],
    nodes: &[([64, 0, 0, 64], 1, 0)],
    sectors: &[[0, 128], [24, 96]],
};

/// Floor area that one leaf draws at each height.
fn floor_areas(scene: &MapScene, subsector: usize) -> Vec<(i32, f32)> {
    let mut areas = std::collections::BTreeMap::<i32, f32>::new();
    for batch in &scene.batches {
        let range = batch.first_index as usize
            ..(batch.first_index + batch.index_count) as usize;
        for corners in scene.indices[range].as_chunks::<3>().0 {
            let corners =
                [0, 1, 2].map(|at| scene.vertices[corners[at] as usize]);
            let height = corners[0].height;
            if corners[0].owner == SurfaceOwner::Subsector(subsector)
                && height.plane.kind == PlaneKind::Floor
                && height.limit == HeightLimit::None
            {
                let points = corners.map(|v| [v.position.x, -v.position.z]);
                *areas.entry(corners[0].position.y as i32).or_default() +=
                    area(&points);
            }
        }
    }
    areas.into_iter().collect()
}

#[test]
fn a_part_a_seg_cuts_off_its_leaf_takes_the_sector_around_it() {
    assert_eq!(
        floor_areas(&CUT_SHORT.scene(), 0),
        [(0, 16.0 * 64.0), (24, 48.0 * 64.0)]
    );
}

/// Two 64 by 64 rooms with 32 units of rock between them. The partition runs
/// 4 units inside the western room and leaves a strip of it to the other leaf.
const STRIP_PAST_ROCK: MapFixture = MapFixture {
    vertices: &[
        [0, 0],
        [0, 64],
        [64, 64],
        [64, 0],
        [96, 0],
        [96, 64],
        [160, 64],
        [160, 0],
    ],
    lines: &[
        (0, 1, 0, None),
        (1, 2, 0, None),
        (2, 3, 0, None),
        (3, 0, 0, None),
        (4, 5, 1, None),
        (5, 6, 1, None),
        (6, 7, 1, None),
        (7, 4, 1, None),
    ],
    sides: &[0, 1],
    segs: &[
        [0, 1, 0, 0],
        [1, 2, 1, 0],
        [2, 3, 2, 0],
        [3, 0, 3, 0],
        [4, 5, 4, 0],
        [5, 6, 5, 0],
        [6, 7, 6, 0],
        [7, 4, 7, 0],
    ],
    subsectors: &[[4, 0], [4, 4]],
    nodes: &[([60, 0, 0, 64], 1, 0)],
    sectors: &[[0, 128], [24, 96]],
};

#[test]
fn zero_length_partition_keeps_both_rooms_bounded_by_their_segs() {
    let map = MapFixture { nodes: &[([60, 0, 0, 0], 1, 0)], ..STRIP_PAST_ROCK };
    let scene = map.scene();
    assert_eq!(floor_areas(&scene, 0), [(0, 64.0 * 64.0)]);
    assert_eq!(floor_areas(&scene, 1), [(24, 64.0 * 64.0)]);
}

#[test]
fn a_strip_of_the_next_room_is_drawn_past_the_rock_beside_it() {
    assert_eq!(
        floor_areas(&STRIP_PAST_ROCK.scene(), 1),
        [(0, 4.0 * 64.0), (24, 64.0 * 64.0)]
    );
}

/// Room A (sector 0) and room B (sector 1) with rock between them. Leaf 0,
/// a thin triangle in front of the south wall of B, has one SEG at B's east
/// end. Past it the leaf's cell runs west along the wall, behind no SEG of its
/// own: through B, the rock, and over the south edge of room A.
const WEDGE_ACROSS_ROOMS: MapFixture = MapFixture {
    vertices: &[
        [0, 8],
        [0, 64],
        [64, 64],
        [64, 8],
        [96, 0],
        [96, 64],
        [160, 64],
        [160, 0],
        [140, 0],
    ],
    lines: &[
        (0, 1, 0, None),
        (1, 2, 0, None),
        (2, 3, 0, None),
        (3, 0, 0, None),
        (4, 5, 1, None),
        (5, 6, 1, None),
        (6, 7, 1, None),
        (7, 4, 1, None),
    ],
    sides: &[0, 1],
    segs: &[[7, 8, 7, 0], [0, 1, 0, 0], [3, 0, 3, 0], [1, 2, 1, 0]],
    subsectors: &[[1, 0], [1, 1], [1, 2], [1, 3]],
    nodes: &[
        ([0, 24, 160, -24], 0, 3),
        ([0, 0, 1, 0], 2, NODE),
        ([0, 0, 0, 1], NODE | 1, 1),
    ],
    sectors: &[[0, 128], [24, 96]],
};

#[test]
fn a_cell_running_past_its_walls_gives_each_room_it_crosses_its_own_floor() {
    let areas = floor_areas(&WEDGE_ACROSS_ROOMS.scene(), 0);

    // The cell is y > 0 under the line from (0, 24) to (160, 0): across room
    // A it is 16 units deep at its west wall and 6.4 at its east.
    let in_room_a = 64.0 * 16.0 - 0.075 * 64.0 * 64.0;
    let own: Vec<_> =
        areas.iter().filter(|(height, _)| *height == 24).collect();
    let handed: Vec<_> =
        areas.iter().filter(|(height, _)| *height == 0).collect();
    assert_eq!(own.len(), 1, "{areas:?}");
    assert_eq!(handed.len(), 1, "{areas:?}");
    assert!((handed[0].1 - in_room_a).abs() < 0.5, "{areas:?}");
}

#[test]
fn a_plane_goes_on_past_an_untextured_step() {
    let scene = CUT_SHORT.scene();

    let past: std::collections::BTreeSet<_> = scene
        .vertices
        .iter()
        .filter_map(|vertex| match vertex.height.limit {
            HeightLimit::Past(step) => {
                assert_eq!(vertex.light.sector, vertex.height.plane.sector);
                assert_eq!(step.kind, vertex.height.plane.kind);
                Some((
                    step.sector,
                    step.kind == PlaneKind::Floor,
                    vertex.position.y as i32,
                ))
            }
            _ => None,
        })
        .collect();

    // Below the floor at 24 the floor at 0, above the ceiling at 96 that at 128.
    assert_eq!(
        past.into_iter().collect::<Vec<_>>(),
        [(1, false, 128), (1, true, 0)]
    );
}

/// A 128 by 64 room with a line of one sector along its middle, line 4, which
/// the partition at x = 64 cuts in two.
const CUT_LINE: MapFixture = MapFixture {
    vertices: &[
        [0, 0],
        [0, 64],
        [128, 64],
        [128, 0],
        [0, 32],
        [128, 32],
        [64, 32],
    ],
    lines: &[
        (0, 1, 0, None),
        (1, 2, 1, None),
        (2, 3, 2, None),
        (3, 0, 3, None),
        (4, 5, 4, Some(5)),
    ],
    sides: &[0; 6],
    segs: &[
        [0, 1, 0, 0],
        [4, 6, 4, 0],
        [6, 4, 4, 1],
        [2, 3, 2, 0],
        [6, 5, 4, 0],
        [5, 6, 4, 1],
    ],
    subsectors: &[[3, 0], [3, 3]],
    nodes: &[([64, 0, 0, 64], 1, 0)],
    sectors: &[[0, 128]],
};

fn is_translucent(material: &SceneMaterial) -> bool {
    matches!(material.kind, SceneMaterialKind::TranslucentWall { .. })
}

/// X and horizontal texture coordinate of both ends of each translucent
/// quad, farthest from `eye` first.
fn blended_ends(scene: &MapScene, eye: [f32; 2]) -> Vec<[(f32, f32); 2]> {
    let mut batches = Vec::new();
    scene.blend_order.far_to_near(eye, &mut batches);
    let ends = |batch: usize| {
        let batch = scene.batches[batch];
        assert!(is_translucent(&scene.materials[batch.material]));
        assert_eq!(batch.index_count, 6);
        let first = batch.first_index as usize;
        [first, first + 1].map(|corner| {
            let vertex = scene.vertices[scene.indices[corner] as usize];
            (vertex.position.x, vertex.uv[0])
        })
    };
    batches.into_iter().map(ends).collect()
}

#[test]
fn a_translucent_line_is_cut_and_ordered_by_the_bsp() {
    let textures = texture_catalog();
    let scene = CUT_LINE.scene_with(&textures, BTreeMap::from([(4, None)]));
    // Each side's columns run from its own left end. In a leaf, the segs
    // that come first cover the others.
    let west = [[(64.0, 1.0), (0.0, 2.0)], [(0.0, 0.0), (64.0, 1.0)]];
    let east = [[(128.0, 0.0), (64.0, 1.0)], [(64.0, 1.0), (128.0, 2.0)]];
    assert_eq!(blended_ends(&scene, [10.0, 10.0]), [east, west].concat());
    assert_eq!(blended_ends(&scene, [90.0, 10.0]), [west, east].concat());

    let opaque = CUT_LINE.scene_with(&textures, BTreeMap::new());
    assert!(opaque.blend_order.is_empty());
    assert!(!opaque.materials.iter().any(is_translucent));
}

#[test]
fn a_translucent_line_keeps_the_table_it_names() {
    let table = LumpName::parse("GLOWMAP").ok();
    let lines = BTreeMap::from([(4, table)]);
    let scene = CUT_LINE.scene_with(&texture_catalog(), lines);
    let kinds: Vec<_> = scene.materials.iter().map(|m| m.kind).collect();
    assert!(kinds.contains(&SceneMaterialKind::TranslucentWall { table }));
    let usual = SceneMaterialKind::TranslucentWall { table: None };
    assert!(!kinds.contains(&usual));
}
