use redlink_resources::{
    FlatCatalog, LumpName, MapLinedef, MapSector, MapSidedef, ResourceStore,
};
use std::collections::BTreeSet;

use super::planes::{append_plane, plane_surface, subsector_sector};
use super::sky::classic_sky_texture;
use super::switches::{WallPart, switch_part};
use super::walls::{PendingSwitch, WallBuilder, WallSpan};
use super::*;

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    let directory_offset =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
    bytes.extend_from_slice(&(directory_offset as i32).to_le_bytes());
    let mut offset = 12_i32;
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded_name = [0; 8];
        encoded_name[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&encoded_name);
        offset += data.len() as i32;
    }
    bytes
}

fn simple_map() -> Vec<u8> {
    let things = [
        16, 0, // x
        32, 0, // y
        90, 0, // angle
        1, 0, // player one
        7, 0, // skill flags
    ];
    simple_map_with_things(&things)
}

fn simple_map_with_things(things: &[u8]) -> Vec<u8> {
    let vertices = [
        0, 0, 0, 0, // (0, 0)
        64, 0, 0, 0, // (64, 0)
    ];
    let linedefs = [
        0, 0, // start
        1, 0, // end
        0, 0, // flags
        0, 0, // special
        0, 0, // tag
        0, 0, // front sidedef
        0xFF, 0xFF, // no back sidedef
    ];
    let mut sidedef = vec![0; 30];
    sidedef[20..25].copy_from_slice(b"WALLA");
    sidedef[28..30].copy_from_slice(&0_u16.to_le_bytes());
    let mut sector = vec![0; 26];
    sector[0..2].copy_from_slice(&0_i16.to_le_bytes());
    sector[2..4].copy_from_slice(&128_i16.to_le_bytes());

    let names = pnames();
    let definitions = texture_x();
    let patch = one_pixel_picture();
    wad(&[
        ("E1M1", b""),
        ("THINGS", things),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
        ("PNAMES", &names),
        ("TEXTURE1", &definitions),
        ("P_START", b""),
        ("PATCHA", &patch),
        ("P_END", b""),
    ])
}

fn one_pixel_picture() -> Vec<u8> {
    vec![1, 0, 1, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 1, 0, 3, 0, 0xFF]
}

fn pnames() -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    bytes.extend_from_slice(b"PATCHA\0\0");
    bytes
}

fn texture_x() -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&8_i32.to_le_bytes());
    bytes.extend_from_slice(b"WALLA\0\0\0");
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&64_i16.to_le_bytes());
    bytes.extend_from_slice(&64_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&1_i16.to_le_bytes());
    bytes.extend_from_slice(&[0; 10]);
    bytes
}

fn texture_catalog() -> WallTextureCatalog {
    let names = pnames();
    let definitions = texture_x();
    let patch = one_pixel_picture();
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "textures.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    resources.decode_wall_textures().unwrap()
}

#[test]
fn builds_one_sided_wall_and_player_camera() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("scene.wad", simple_map()).unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();

    let textures = resources.decode_wall_textures().unwrap();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &BTreeSet::new(),
        &TextureRules::classic(),
    )
    .unwrap();
    assert_eq!(scene.vertices.len(), 4);
    assert_eq!(scene.indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(
        scene.materials,
        [SceneMaterial {
            name: LumpName::parse("WALLA").unwrap(),
            kind: SceneMaterialKind::Wall,
        }]
    );
    assert_eq!(
        scene.batches,
        [SceneBatch { material: 0, first_index: 0, index_count: 6 }]
    );
    assert_eq!(scene.vertices[0].position, Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(scene.vertices[2].position, Vec3::new(64.0, 128.0, 0.0));
    assert_eq!(scene.vertices[0].uv, [0.0, 2.0]);
    assert_eq!(scene.vertices[2].uv, [1.0, 0.0]);
    assert_eq!(scene.camera.position, Vec3::new(16.0, 41.0, -32.0));
    assert!(scene.camera.forward.abs_diff_eq(Vec3::NEG_Z, 0.000_001));
}

#[test]
fn the_last_player_one_start_is_the_real_start() {
    let thing = |x: i16, y: i16, type_id: u16| {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&x.to_le_bytes());
        bytes.extend_from_slice(&y.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&type_id.to_le_bytes());
        bytes.extend_from_slice(&7_u16.to_le_bytes());
        bytes
    };
    // An inert duplicate start, the real start, then an unrelated thing.
    let things =
        [thing(-512, -512, 1), thing(48, 16, 1), thing(0, 0, 2)].concat();
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes("starts.wad", simple_map_with_things(&things))
        .unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();

    let start = crate::map::player_one_start(&map).unwrap();
    assert_eq!((start.x, start.y), (48.0, 16.0));
    let textures = resources.decode_wall_textures().unwrap();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &BTreeSet::new(),
        &TextureRules::classic(),
    )
    .unwrap();
    assert_eq!(scene.camera.position, Vec3::new(48.0, 41.0, -16.0));
}

#[test]
fn two_sided_line_emits_only_height_differences() {
    let wall = LumpName::parse("WALLA").unwrap();
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags: 0,
        special: 0,
        tag: 0,
    };
    let start = redlink_resources::MapVertex { x: 0.0, y: 0.0 };
    let end = redlink_resources::MapVertex { x: 64.0, y: 0.0 };
    let sides = [
        MapSidedef {
            sector: 0,
            x_offset: 0,
            y_offset: 0,
            upper: Some(wall),
            lower: Some(wall),
            middle: None,
        },
        MapSidedef {
            sector: 1,
            x_offset: 0,
            y_offset: 0,
            upper: Some(wall),
            lower: Some(wall),
            middle: None,
        },
    ];
    let sectors = [
        MapSector {
            floor_height: 24,
            ceiling_height: 96,
            floor_flat: None,
            ceiling_flat: None,
            light_level: 255,
            special: 0,
            tag: 0,
        },
        MapSector {
            floor_height: 0,
            ceiling_height: 128,
            floor_flat: None,
            ceiling_flat: None,
            light_level: 255,
            special: 0,
            tag: 0,
        },
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut materials = Vec::new();
    let mut batches = Vec::new();
    let textures = texture_catalog();

    append_line_walls(
        (0, line),
        start,
        end,
        &sides,
        &sectors,
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &mut vertices,
        &mut indices,
        &mut materials,
        &mut batches,
        &textures,
    )
    .unwrap();

    assert_eq!(vertices.len(), 8);
    assert_eq!(indices.len(), 12);
    assert_eq!(vertices[0].position.x, 64.0);
    assert_eq!(vertices[1].position.x, 0.0);
    assert_eq!(vertices[0].position.y, 0.0);
    assert_eq!(vertices[2].position.y, 24.0);
    assert_eq!(vertices[4].position.y, 96.0);
    assert_eq!(vertices[6].position.y, 128.0);
    // The back side is seen from the line's left, so its left edge is the
    // line's end vertex and texture columns start there, unmirrored.
    assert_eq!(vertices[0].uv[0], 0.0);
    assert_eq!(vertices[1].uv[0], 1.0);
}

#[test]
fn back_side_texture_offset_starts_at_the_line_end_vertex() {
    let wall = LumpName::parse("WALLA").unwrap();
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags: 0,
        special: 0,
        tag: 0,
    };
    let start = redlink_resources::MapVertex { x: 0.0, y: 0.0 };
    let end = redlink_resources::MapVertex { x: 32.0, y: 0.0 };
    let side = |sector, x_offset| MapSidedef {
        sector,
        x_offset,
        y_offset: 0,
        upper: None,
        lower: Some(wall),
        middle: None,
    };
    let sector = |floor_height| MapSector {
        floor_height,
        ceiling_height: 128,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 255,
        special: 0,
        tag: 0,
    };
    let lower_wall_u = |front_floor, back_floor| {
        let mut vertices = Vec::new();
        append_line_walls(
            (0, line),
            start,
            end,
            &[side(0, 16), side(1, 16)],
            &[sector(front_floor), sector(back_floor)],
            &BTreeSet::new(),
            None,
            &TextureRules::classic().switches,
            &mut vertices,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut Vec::new(),
            &texture_catalog(),
        )
        .unwrap();
        (
            [vertices[0].position.x, vertices[1].position.x],
            [vertices[0].uv[0], vertices[1].uv[0]],
        )
    };
    // Front lower wall: left edge is the start vertex.
    assert_eq!(lower_wall_u(0, 24), ([0.0, 32.0], [0.25, 0.75]));
    // Back lower wall: left edge is the end vertex, same column advance.
    assert_eq!(lower_wall_u(24, 0), ([32.0, 0.0], [0.25, 0.75]));
}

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
fn missing_player_start_is_a_scene_error() {
    let mut resources = ResourceStore::new();
    let empty = wad(&[
        ("E1M2", b""),
        ("THINGS", b""),
        ("LINEDEFS", b""),
        ("SIDEDEFS", b""),
        ("VERTEXES", b""),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", b""),
    ]);
    resources.mount_wad_bytes("empty.wad", empty).unwrap();
    let empty_id =
        resources.find_map(LumpName::parse("E1M2").unwrap()).unwrap();
    let map = resources.decode_map(empty_id).unwrap();

    assert_eq!(
        build_map_scene(
            &map,
            &WallTextureCatalog::default(),
            &FlatCatalog::default(),
            &BTreeSet::new(),
            &TextureRules::classic()
        ),
        Err(SceneError::MissingPlayerStart)
    );
}

#[test]
fn degenerate_spans_do_not_create_triangles() {
    let point = redlink_resources::MapVertex { x: 5.0, y: 5.0 };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut materials = Vec::new();
    let mut batches = Vec::new();
    let textures = texture_catalog();
    let side = MapSidedef {
        sector: 0,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    };
    let wall = LumpName::parse("WALLA").unwrap();
    let sectors = [MapSector {
        floor_height: 64,
        ceiling_height: 64,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 255,
        special: 0,
        tag: 0,
    }];
    let moving = BTreeSet::new();
    let mut builder = WallBuilder {
        vertices: &mut vertices,
        indices: &mut indices,
        materials: &mut materials,
        batches: &mut batches,
        textures: &textures,
        sectors: &sectors,
        moving: &moving,
        sky: None,
        line: 0,
        switch_part: None,
        pending_switch: None,
    };
    let span = WallSpan {
        bottom: unlimited(ScenePlane::floor(0)),
        top: unlimited(ScenePlane::ceiling(0)),
        anchor: ScenePlane::ceiling(0),
        anchor_offset: 0,
        anchor_above_texture: false,
        sky: false,
        part: WallPart::Middle,
    };
    builder.append_span(point, point, span, &side, wall).unwrap();
    builder
        .append_span(
            redlink_resources::MapVertex { x: 0.0, y: 0.0 },
            redlink_resources::MapVertex { x: 1.0, y: 0.0 },
            span,
            &side,
            wall,
        )
        .unwrap();
    assert!(vertices.is_empty());
    assert!(indices.is_empty());
}

#[test]
fn noclip_controller_moves_and_clamps_pitch() {
    let camera = Camera { position: Vec3::ZERO, forward: Vec3::X };
    let mut controller = NoclipController::new(camera, 100.0);
    controller.update(
        CameraInput {
            forward: 1.0,
            yaw: 90.0_f32.to_radians(),
            pitch: 180.0_f32.to_radians(),
            ..CameraInput::default()
        },
        0.5,
    );
    let camera = controller.camera();
    assert!(camera.position.abs_diff_eq(Vec3::new(0.0, 0.0, -50.0), 0.001));
    assert!(camera.forward.y < 1.0);
    assert!(camera.forward.y > 0.99);
}

#[test]
fn walls_are_lit_by_their_own_sector_with_classic_axis_contrast() {
    let wall = LumpName::parse("WALLA").unwrap();
    let side = |sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: Some(wall),
        lower: Some(wall),
        middle: Some(wall),
    };
    // Each side has one visible span: the front a lower, the back an upper.
    let sectors = [bounds(0, 96), bounds(32, 128)];
    let textures = texture_catalog();
    let lights = |end: (f64, f64), back: Option<usize>| {
        let line = MapLinedef {
            start: 0,
            end: 1,
            front: Some(0),
            back,
            flags: 0,
            special: 0,
            tag: 0,
        };
        let mut vertices = Vec::new();
        append_line_walls(
            (0, line),
            redlink_resources::MapVertex { x: 0.0, y: 0.0 },
            redlink_resources::MapVertex { x: end.0, y: end.1 },
            &[side(0), side(1)],
            &sectors,
            &BTreeSet::new(),
            None,
            &TextureRules::classic().switches,
            &mut vertices,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut Vec::new(),
            &textures,
        )
        .unwrap();
        let mut lights: Vec<_> =
            vertices.iter().map(|vertex| vertex.light).collect();
        lights.dedup();
        lights
    };
    let light = |sector, surface| VertexLight { sector, surface };

    assert_eq!(lights((64., 0.), None), [light(0, SurfaceKind::DarkWall)]);
    assert_eq!(lights((0., 64.), None), [light(0, SurfaceKind::BrightWall)]);
    assert_eq!(lights((64., 64.), None), [light(0, SurfaceKind::Wall)]);
    // Each side of a two-sided line is lit by the sector it faces.
    assert_eq!(
        lights((64., 64.), Some(1)),
        [light(0, SurfaceKind::Wall), light(1, SurfaceKind::Wall)]
    );
}

#[test]
fn classic_sky_texture_follows_episode_and_map_number() {
    let sky = |map| classic_sky_texture(map).unwrap();
    for (map, texture) in [
        ("E1M1", "SKY1"),
        ("E2M9", "SKY2"),
        ("E3M4", "SKY3"),
        ("E4M2", "SKY4"),
        ("MAP01", "SKY1"),
        ("MAP11", "SKY1"),
        ("MAP12", "SKY2"),
        ("MAP20", "SKY2"),
        ("MAP21", "SKY3"),
        ("MAP32", "SKY3"),
        ("START", "SKY1"),
    ] {
        assert_eq!(sky(map).as_str(), texture, "{map}");
    }
    // A map whose sky texture is not mounted has no sky surfaces.
    assert_eq!(Sky::for_map("E1M1", &texture_catalog(), &[]), None);
}

/// A sky whose texture is the fixture catalog's only wall texture.
fn fixture_sky(tops: &[Option<usize>]) -> Sky<'_> {
    Sky {
        flat: LumpName::parse(SKY_FLAT).unwrap(),
        texture: LumpName::parse("WALLA").unwrap(),
        tops,
    }
}

fn sky_sector(ceiling_height: i32) -> MapSector {
    MapSector {
        ceiling_flat: Some(LumpName::parse(SKY_FLAT).unwrap()),
        ..bounds(0, ceiling_height)
    }
}

#[test]
fn sky_flats_become_sky_surfaces_and_stay_empty_without_a_texture() {
    let sky = fixture_sky(&[]);
    let flats = FlatCatalog::default();
    let sky_material =
        SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Wall };
    for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
        assert_eq!(
            plane_surface(sky.flat, kind, Some(sky), &flats),
            Ok(Some((sky_material, SurfaceKind::Sky)))
        );
    }
    assert_eq!(
        plane_surface(sky.flat, PlaneKind::Ceiling, None, &flats),
        Ok(None)
    );
    // An ordinary flat is still required to exist.
    let other = LumpName::parse("FLOOR0").unwrap();
    assert_eq!(
        plane_surface(other, PlaneKind::Floor, Some(sky), &flats),
        Err(SceneError::MissingFlat(other))
    );
}

#[test]
fn connected_sky_sectors_share_their_highest_ceiling() {
    let sectors = [
        sky_sector(128),
        sky_sector(256),
        bounds(0, 512),
        sky_sector(64),
        sky_sector(256),
    ];
    // 0-1 and 1-4 are sky to sky; sector 3 touches only the roofed 2.
    let links = [(0, 1), (1, 2), (2, 3), (4, 1), (9, 0)];
    assert_eq!(
        sky_group_tops(&sectors, links.into_iter()),
        // Of the two equally high sectors the lower index is the top.
        [Some(1), Some(1), None, Some(3), Some(1)]
    );
}

/// Sky quads of the front side of a line from sector 0, as bottom and top
/// heights, with `back` as its other sector, if any.
fn sky_quads(
    sectors: &[MapSector],
    tops: &[Option<usize>],
    back: Option<usize>,
) -> Vec<(f32, f32)> {
    let side = |sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    };
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: back.map(|_| 1),
        flags: 0,
        special: 0,
        tag: 0,
    };
    let mut vertices = Vec::new();
    append_line_walls(
        (0, line),
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        &[side(0), side(back.unwrap_or(0))],
        sectors,
        &BTreeSet::new(),
        Some(fixture_sky(tops)),
        &TextureRules::classic().switches,
        &mut vertices,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &texture_catalog(),
    )
    .unwrap();
    assert!(
        vertices.iter().all(|vertex| vertex.light.surface == SurfaceKind::Sky)
    );
    vertices
        .as_chunks::<4>()
        .0
        .iter()
        .map(|quad| (quad[0].position.y, quad[2].position.y))
        .collect()
}

#[test]
fn sky_closes_the_gap_above_everything_that_bounds_a_sky_sector() {
    // Sector 0 (sky at 128) belongs to a group whose top, sector 2, is at
    // 256; sector 1 varies.
    let with = |other: MapSector| [sky_sector(128), other, sky_sector(256)];
    let tops = |other| [Some(2), other, Some(2)];

    // Above a one-sided wall, from the sector's own ceiling.
    assert_eq!(
        sky_quads(&with(bounds(0, 0)), &tops(None), None),
        [(128.0, 256.0)]
    );
    // Above a neighbour without sky, also from the sector's own ceiling.
    assert_eq!(
        sky_quads(&with(bounds(0, 300)), &tops(None), Some(1)),
        [(128.0, 256.0)]
    );
    // Across a line to a neighbour with sky and the same light level the
    // view stays open in both directions, whatever the two heights.
    for neighbour in [96, 128, 200] {
        let sectors = with(sky_sector(neighbour));
        assert!(sky_quads(&sectors, &tops(Some(2)), Some(1)).is_empty());
    }
    // A closed opening clips even with equal light: here the neighbour's
    // floor is at this sector's ceiling, and from the neighbour's side
    // this sector's ceiling is at its floor.
    let plateau = MapSector { floor_height: 128, ..sky_sector(200) };
    assert_eq!(
        sky_quads(&with(plateau), &tops(Some(2)), Some(1)),
        [(200.0, 256.0), (128.0, 256.0)]
    );
    // With a different light level each side clips the view at the other
    // sector's ceiling: the front side first, then the back side. The
    // neighbour may be lower...
    let dim = |ceiling| MapSector { light_level: 128, ..sky_sector(ceiling) };
    assert_eq!(
        sky_quads(&with(dim(96)), &tops(Some(2)), Some(1)),
        [(96.0, 256.0), (128.0, 256.0)]
    );
    // ...or higher, where the view from sector 0 stays open up to it.
    assert_eq!(
        sky_quads(&with(dim(200)), &tops(Some(2)), Some(1)),
        [(200.0, 256.0), (128.0, 256.0)]
    );
    // Into the group's highest sector nothing closes the view; seen from
    // it, the sky reaches down to the lower ceiling.
    let top_is_other = [sky_sector(128), dim(256)];
    assert_eq!(
        sky_quads(&top_is_other, &[Some(1), Some(1)], Some(1)),
        [(128.0, 256.0)]
    );
    // A sky sector that is its own top needs nothing above its walls.
    assert!(sky_quads(&[sky_sector(128)], &[Some(0)], None).is_empty());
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

    let polygon = crate::map::subsector_polygon(&edges, &vertices).unwrap();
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

    assert!(crate::map::subsector_polygon(&edges, &vertices).is_none());
}

fn door_side(sector: usize, upper: bool, middle: bool) -> MapSidedef {
    let wall = LumpName::parse("WALLA").unwrap();
    MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: upper.then_some(wall),
        lower: None,
        middle: middle.then_some(wall),
    }
}

fn bounds(floor_height: i32, ceiling_height: i32) -> MapSector {
    MapSector {
        floor_height,
        ceiling_height,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 255,
        special: 0,
        tag: 0,
    }
}

/// Builds walls for a room (sector 0, 0..128) beside a closed door
/// (sector 1, 0..0): the room's upper wall over the door line, and one
/// lower-unpegged door track inside the door sector.
fn closed_door_walls(moving: &BTreeSet<usize>) -> Vec<SceneVertex> {
    let start = redlink_resources::MapVertex { x: 0.0, y: 0.0 };
    let end = redlink_resources::MapVertex { x: 64.0, y: 0.0 };
    let door_line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags: 0,
        special: 1,
        tag: 0,
    };
    let track = MapLinedef {
        start: 0,
        end: 1,
        front: Some(2),
        back: None,
        flags: 0x10,
        special: 0,
        tag: 0,
    };
    let sides = [
        door_side(0, true, false),
        door_side(1, false, false),
        door_side(1, false, true),
    ];
    let sectors = [bounds(0, 128), bounds(0, 0)];
    let mut vertices = Vec::new();
    for (index, line) in [door_line, track].into_iter().enumerate() {
        append_line_walls(
            (index, line),
            start,
            end,
            &sides,
            &sectors,
            moving,
            None,
            &TextureRules::classic().switches,
            &mut vertices,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut Vec::new(),
            &texture_catalog(),
        )
        .unwrap();
    }
    vertices
}

#[test]
fn empty_spans_of_static_sectors_are_still_omitted() {
    // Only the room's upper wall has height while the door is closed.
    assert_eq!(closed_door_walls(&BTreeSet::new()).len(), 4);
}

#[test]
fn spans_beside_moving_sectors_exist_while_empty_and_follow_live_planes() {
    let vertices = closed_door_walls(&BTreeSet::from([1]));
    assert_eq!(vertices.len(), 8, "door track must exist while closed");
    let (upper, track) = vertices.split_at(4);
    // Each wall reports the line it belongs to.
    assert!(upper.iter().all(|vertex| vertex.owner == SurfaceOwner::Line(0)));
    assert!(track.iter().all(|vertex| vertex.owner == SurfaceOwner::Line(1)));

    // Live table: room floor, room ceiling, door floor, door ceiling.
    let opened = [0.0, 128.0, 0.0, 72.0];
    let resolved = |vertex: &SceneVertex| vertex.resolve(&opened).unwrap();
    // The upper wall's bottom edge rides on the door ceiling, and its
    // pegged texture moves with it rather than sliding over the wall.
    assert_eq!(resolved(&upper[0]), (72.0, 1.0));
    assert_eq!(resolved(&upper[3]).0, 128.0);
    assert_eq!(upper[0].uv[1], 1.0);
    // The lower-unpegged track grows with the door and stays anchored to
    // the floor.
    assert_eq!(resolved(&track[0]), (0.0, 1.0));
    assert_eq!(resolved(&track[3]).0, 72.0);
    assert!((resolved(&track[3]).1 - (64.0 - 72.0) / 64.0).abs() < 1e-6);

    // A door ceiling above the room ceiling collapses the upper wall
    // instead of inverting it.
    let overshoot = [0.0, 128.0, 0.0, 200.0];
    assert_eq!(upper[0].resolve(&overshoot).unwrap().0, 128.0);
}

#[test]
fn resolving_initial_heights_reproduces_initial_vertices() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("scene.wad", simple_map()).unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();
    let textures = resources.decode_wall_textures().unwrap();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &BTreeSet::new(),
        &TextureRules::classic(),
    )
    .unwrap();
    let heights: Vec<f32> = map
        .sectors()
        .flat_map(|sector| {
            [sector.floor_height as f32, sector.ceiling_height as f32]
        })
        .collect();
    for vertex in &scene.vertices {
        assert_eq!(
            vertex.resolve(&heights),
            Some((vertex.position.y, vertex.uv[1]))
        );
    }
    assert_eq!(scene.vertices[0].resolve(&[]), None);
}

/// Vertices of a two-sided line between sector 0 and sector 1 whose front
/// side carries the fixture's 64-unit-high texture as a middle texture.
fn masked_line(
    sectors: &[MapSector; 2],
    flags: u32,
    y_offset: i32,
    moving: &BTreeSet<usize>,
) -> Vec<SceneVertex> {
    let wall = LumpName::parse("WALLA").unwrap();
    let side = |sector, middle| MapSidedef {
        sector,
        x_offset: 0,
        y_offset,
        upper: None,
        lower: None,
        middle,
    };
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags,
        special: 0,
        tag: 0,
    };
    let mut vertices = Vec::new();
    append_line_walls(
        (0, line),
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 128.0, y: 64.0 },
        &[side(0, Some(wall)), side(1, None)],
        sectors,
        moving,
        None,
        &TextureRules::classic().switches,
        &mut vertices,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &texture_catalog(),
    )
    .unwrap();
    vertices
}

/// Bottom and top `(height, v)` of a masked quad at its initial heights.
fn masked_extent(vertices: &[SceneVertex]) -> [(f32, f32); 2] {
    assert_eq!(vertices.len(), 4, "one quad, on the side with the texture");
    assert!(vertices.iter().all(|vertex| vertex.masked.is_some()));
    [0, 2].map(|corner| (vertices[corner].position.y, vertices[corner].uv[1]))
}

#[test]
fn masked_middle_texture_is_drawn_once_inside_the_opening() {
    let still = BTreeSet::new();
    let tall = [bounds(0, 200), bounds(0, 200)];
    // Hung from the lower ceiling: one 64-unit copy, not tiled downwards.
    assert_eq!(
        masked_extent(&masked_line(&tall, 0, 0, &still)),
        [(136.0, 1.0), (200.0, 0.0)]
    );
    // Lower unpegged: standing on the higher floor.
    assert_eq!(
        masked_extent(&masked_line(&tall, 0x10, 0, &still)),
        [(0.0, 1.0), (64.0, 0.0)]
    );
    // A positive offset pushes the top into the ceiling, which clips it.
    assert_eq!(
        masked_extent(&masked_line(&tall, 0, 16, &still)),
        [(152.0, 1.0), (200.0, 0.25)]
    );
    // The opening is between the higher floor and the lower ceiling.
    let stepped = [bounds(0, 128), bounds(48, 96)];
    assert_eq!(
        masked_extent(&masked_line(&stepped, 0, 0, &still)),
        [(48.0, 0.75), (96.0, 0.0)]
    );
    assert_eq!(
        masked_extent(&masked_line(&stepped, 0x10, 0, &still)),
        [(48.0, 1.0), (96.0, 0.25)]
    );
    // The texture is lit like a wall by the sector its side faces.
    let vertices = masked_line(&tall, 0, 0, &still);
    assert!(vertices.iter().all(|vertex| {
        vertex.light == VertexLight { sector: 0, surface: SurfaceKind::Wall }
    }));
}

#[test]
fn masked_middle_texture_follows_live_planes_and_collapses_when_closed() {
    let closed = [bounds(0, 128), bounds(0, 0)];
    assert!(masked_line(&closed, 0, 0, &BTreeSet::new()).is_empty());

    // Beside a sector that can move, the closed opening keeps its quad.
    let vertices = masked_line(&closed, 0, 0, &BTreeSet::from([1]));
    assert_eq!(masked_extent(&vertices), [(0.0, 0.0), (0.0, 0.0)]);
    let resolve = |heights: &[f32; 4]| {
        [0, 2].map(|corner| vertices[corner].resolve(heights).unwrap())
    };
    // [floor, ceiling] of both sectors: the door sector opens to 100.
    assert_eq!(resolve(&[0.0, 128.0, 0.0, 100.0]), [(36.0, 1.0), (100.0, 0.0)]);
    assert_eq!(resolve(&[0.0, 128.0, 0.0, 40.0]), [(0.0, 0.625), (40.0, 0.0)]);
    // Planes that passed each other collapse the texture.
    assert_eq!(resolve(&[0.0, 128.0, 0.0, -8.0]), [(0.0, 0.0), (0.0, 0.0)]);
    assert!(vertices[0].resolve(&[0.0, 128.0]).is_none());
}

fn flat_catalog(names: &[&str]) -> FlatCatalog {
    let flat = vec![0; 64 * 64];
    let mut lumps: Vec<(&str, &[u8])> = vec![("F_START", b"")];
    lumps.extend(names.iter().map(|name| (*name, flat.as_slice())));
    lumps.push(("F_END", b""));
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("flats.wad", wad(&lumps)).unwrap();
    resources.decode_flats().unwrap()
}

fn flat_material(name: &str) -> SceneMaterial {
    SceneMaterial {
        name: LumpName::parse(name).unwrap(),
        kind: SceneMaterialKind::Flat,
    }
}

fn scene_with(
    materials: Vec<SceneMaterial>,
    batch_materials: &[usize],
    animations: Vec<SceneAnimation>,
) -> MapScene {
    MapScene {
        vertices: Vec::new(),
        indices: Vec::new(),
        materials,
        batches: batch_materials
            .iter()
            .map(|material| SceneBatch {
                material: *material,
                first_index: 0,
                index_count: 0,
            })
            .collect(),
        animations,
        switches: Vec::new(),
        camera: Camera { position: Vec3::ZERO, forward: Vec3::X },
        diagnostics: SceneDiagnostics::default(),
    }
}

#[test]
fn animated_ranges_in_use_bring_all_their_frames() {
    // The range is whatever lies between its ends in directory order.
    let flats =
        flat_catalog(&["FLOOR0", "NUKAGE1", "EXTRA", "NUKAGE3", "BLOOD1"]);
    let mut materials = vec![flat_material("FLOOR0"), flat_material("EXTRA")];
    let animations = animation::add_animations(
        &mut materials,
        &texture_catalog(),
        &flats,
        &TextureRules::classic().animations,
    );

    assert_eq!(
        materials,
        [
            flat_material("FLOOR0"),
            flat_material("EXTRA"),
            flat_material("NUKAGE1"),
            flat_material("NUKAGE3"),
        ]
    );
    assert_eq!(
        animations,
        [SceneAnimation {
            frames: vec![2, 1, 3],
            first_position: 1,
            seconds_per_frame: 8.0 / 35.0
        }]
    );

    // A range no material uses, or with a missing end, adds nothing.
    let mut unused = vec![flat_material("FLOOR0")];
    assert!(
        animation::add_animations(
            &mut unused,
            &texture_catalog(),
            &flats,
            &TextureRules::classic().animations
        )
        .is_empty()
    );
    assert_eq!(unused.len(), 1);
}

#[test]
fn animated_batches_advance_every_eight_tics_from_their_own_frame() {
    let materials =
        ["FLOOR0", "NUKAGE1", "NUKAGE2", "NUKAGE3"].map(flat_material).to_vec();
    let animation = SceneAnimation {
        frames: vec![1, 2, 3],
        first_position: 0,
        seconds_per_frame: 8.0 / 35.0,
    };
    let scene = scene_with(materials, &[0, 1, 2, 3, 1], vec![animation]);
    let shown = |tics: f64| {
        let mut out = Vec::new();
        scene.batch_materials(tics / 35.0, |_| false, &mut out);
        out
    };

    assert_eq!(shown(0.0), [0, 1, 2, 3, 1]);
    assert_eq!(shown(7.9), [0, 1, 2, 3, 1]);
    assert_eq!(shown(8.0), [0, 2, 3, 1, 2]);
    assert_eq!(shown(16.0), [0, 3, 1, 2, 3]);
    assert_eq!(shown(24.0), [0, 1, 2, 3, 1]);

    // Classic frame selection counts from the range's position among all
    // definitions, which shifts the phase of the whole range.
    let shifted = SceneAnimation {
        frames: vec![1, 2, 3],
        first_position: 4,
        seconds_per_frame: 8.0 / 35.0,
    };
    let scene = scene_with(scene.materials.clone(), &[1, 2, 3], vec![shifted]);
    let mut out = Vec::new();
    scene.batch_materials(0.0, |_| false, &mut out);
    assert_eq!(out, [2, 3, 1]);
}

/// A catalog defining each of `names` as a one-patch 64x64 texture.
fn texture_catalog_with(names: &[&str]) -> WallTextureCatalog {
    let count = names.len() as i32;
    let mut definitions = count.to_le_bytes().to_vec();
    for index in 0..count {
        definitions
            .extend_from_slice(&(4 + 4 * count + 32 * index).to_le_bytes());
    }
    for name in names {
        let mut encoded = [0; 8];
        encoded[..name.len()].copy_from_slice(name.as_bytes());
        definitions.extend_from_slice(&encoded);
        definitions.extend_from_slice(&0_i32.to_le_bytes());
        definitions.extend_from_slice(&64_i16.to_le_bytes());
        definitions.extend_from_slice(&64_i16.to_le_bytes());
        definitions.extend_from_slice(&0_i32.to_le_bytes());
        definitions.extend_from_slice(&1_i16.to_le_bytes());
        definitions.extend_from_slice(&[0; 10]);
    }
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "textures.wad",
            wad(&[
                ("PNAMES", &pnames()),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &one_pixel_picture()),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    resources.decode_wall_textures().unwrap()
}

#[test]
fn switch_part_follows_the_classic_list_then_top_middle_bottom() {
    let name = |name| Some(LumpName::parse(name).unwrap());
    let part = |top, middle, bottom| {
        switch_part(top, middle, bottom, &TextureRules::classic().switches)
            .map(|(part, other)| (part, other.as_str().to_owned()))
    };
    let found = |part, other: &str| Some((part, other.to_owned()));

    assert_eq!(
        part(None, name("SW1BRCOM"), None),
        found(WallPart::Middle, "SW2BRCOM")
    );
    // A map may start with the pressed look; the press shows the other.
    assert_eq!(
        part(name("WALLA"), None, name("SW2EXIT")),
        found(WallPart::Bottom, "SW1EXIT")
    );
    // Earlier list entries win over later ones, whatever part they are on.
    assert_eq!(
        part(name("SW1SKULL"), name("SW1BRN1"), None),
        found(WallPart::Middle, "SW2BRN1")
    );
    // The same switch on several parts changes the topmost.
    assert_eq!(
        part(name("SW1EXIT"), name("SW1EXIT"), name("SW1EXIT")),
        found(WallPart::Top, "SW2EXIT")
    );
    assert_eq!(part(name("WALLA"), name("SW1NOPE"), name("SW3EXIT")), None);
}

#[test]
fn isolated_batches_hold_exactly_their_range() {
    let batch = |material, first_index, index_count| SceneBatch {
        material,
        first_index,
        index_count,
    };
    let mut batches = vec![batch(0, 0, 18), batch(1, 18, 6), batch(0, 24, 12)];
    let found =
        isolate_batches(&mut batches, &[(6, 6), (18, 6), (30, 6), (90, 6)]);
    assert_eq!(
        batches,
        [
            batch(0, 0, 6),
            batch(0, 6, 6),
            batch(0, 12, 6),
            batch(1, 18, 6),
            batch(0, 24, 6),
            batch(0, 30, 6),
        ]
    );
    assert_eq!(found, [Some(1), Some(3), Some(5), None]);
}

#[test]
fn a_switch_wall_becomes_a_switch_surface_that_shows_the_other_texture() {
    let textures = texture_catalog_with(&["WALLA", "SW1BRCOM", "SW2BRCOM"]);
    let name = |name| LumpName::parse(name).unwrap();
    let side = MapSidedef {
        sector: 0,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: Some(name("SW1BRCOM")),
    };
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: None,
        flags: 0,
        special: 103,
        tag: 1,
    };
    let mut materials = Vec::new();
    let mut indices = vec![0; 12];
    let pending = append_line_walls(
        (0, line),
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        &[side],
        &[bounds(0, 128)],
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &mut Vec::new(),
        &mut indices,
        &mut materials,
        &mut Vec::new(),
        &textures,
    )
    .unwrap();

    // The pressed look is a material of the scene although no wall uses it.
    let wall = |name| SceneMaterial { name, kind: SceneMaterialKind::Wall };
    assert_eq!(materials, [wall(name("SW2BRCOM")), wall(name("SW1BRCOM"))]);
    assert_eq!(
        pending,
        Some(PendingSwitch { first_index: 12, toggled_material: 0 })
    );

    // A line whose pressed texture is not mounted has no switch surface.
    let lonely = texture_catalog_with(&["WALLA", "SW1BRCOM"]);
    let pending = append_line_walls(
        (0, line),
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        &[side],
        &[bounds(0, 128)],
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &lonely,
    )
    .unwrap();
    assert_eq!(pending, None);
}

#[test]
fn toggled_switch_batches_show_their_other_material() {
    let materials = ["SW1BRCOM", "SW2BRCOM", "WALLA"]
        .map(|name| SceneMaterial {
            name: LumpName::parse(name).unwrap(),
            kind: SceneMaterialKind::Wall,
        })
        .to_vec();
    let mut scene = scene_with(materials, &[2, 0, 0], Vec::new());
    scene.switches =
        vec![SceneSwitch { line: 7, batch: 1, toggled_material: 1 }];
    let shown = |toggled_line: Option<usize>| {
        let mut out = Vec::new();
        scene.batch_materials(0.0, |line| Some(line) == toggled_line, &mut out);
        out
    };
    assert_eq!(shown(None), [2, 0, 0]);
    // Only the switch surface changes, not other walls with its texture.
    assert_eq!(shown(Some(7)), [2, 1, 0]);
    assert_eq!(shown(Some(8)), [2, 0, 0]);
}

#[test]
fn texture_rules_decide_what_animates_how_fast_and_which_pairs_switch() {
    // A range the classic list does not have, at 2 tics a frame.
    let flats = flat_catalog(&["GLOW1", "GLOW2", "NUKAGE1", "NUKAGE2"]);
    let range = AnimatedRange {
        kind: SceneMaterialKind::Flat,
        first: LumpName::parse("GLOW1").unwrap(),
        last: LumpName::parse("GLOW2").unwrap(),
        seconds_per_frame: 2.0 / 35.0,
    };
    let stopped = AnimatedRange { seconds_per_frame: 0.0, ..range };
    let mut materials = vec![flat_material("GLOW1"), flat_material("NUKAGE1")];
    let animations = animation::add_animations(
        &mut materials,
        &texture_catalog(),
        &flats,
        &[stopped, range],
    );
    // Only the listed range animates, and one without a frame time is
    // left out.
    assert_eq!(
        animations,
        [SceneAnimation {
            frames: vec![0, 2],
            first_position: 0,
            seconds_per_frame: 2.0 / 35.0,
        }]
    );
    let scene = scene_with(materials, &[0], animations);
    let shown = |tics: f64| {
        let mut out = Vec::new();
        scene.batch_materials(tics / 35.0, |_| false, &mut out);
        out
    };
    assert_eq!([shown(0.0), shown(2.0), shown(4.0)], [[0], [2], [0]]);

    // Switch pairs need not follow the classic naming.
    let name = |name| LumpName::parse(name).unwrap();
    let pairs = [[name("LEVERUP"), name("LEVERDN")]];
    assert_eq!(
        switch_part(None, Some(name("LEVERDN")), None, &pairs),
        Some((WallPart::Middle, name("LEVERUP")))
    );
    assert_eq!(switch_part(None, Some(name("SW1EXIT")), None, &pairs), None);
}

#[test]
fn boom_definition_lumps_replace_the_classic_lists_only_under_boom_rules() {
    use crate::rules::{CompatLevel, CompatibilityProfile, GameFamily};
    let name = |name| LumpName::parse(name).unwrap();
    let animated = [AnimatedDefinition {
        wall_texture: true,
        first: name("GLOW1"),
        last: name("GLOW4"),
        tics: 7,
    }];
    let switches = [SwitchDefinition {
        textures: [name("LEVERUP"), name("LEVERDN")],
        game_version: 3,
    }];
    let rules = |level, animated, switches| {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        TextureRules::for_profile(profile, animated, switches)
    };
    let classic = TextureRules::classic();

    let boom =
        rules(CompatLevel::Boom, Some(&animated[..]), Some(&switches[..]));
    assert_eq!(
        boom.animations,
        [AnimatedRange {
            kind: SceneMaterialKind::Wall,
            first: name("GLOW1"),
            last: name("GLOW4"),
            seconds_per_frame: 0.2,
        }]
    );
    assert_eq!(boom.switches, [[name("LEVERUP"), name("LEVERDN")]]);

    // A lump that is absent leaves its classic list in place.
    let only_switches = rules(CompatLevel::Mbf21, None, Some(&switches[..]));
    assert_eq!(only_switches.animations, classic.animations);
    assert_eq!(only_switches.switches, boom.switches);

    // Before Boom the lumps are not read at all.
    assert_eq!(
        rules(CompatLevel::Doom19, Some(&animated[..]), Some(&switches[..])),
        classic
    );
}
