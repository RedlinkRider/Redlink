//! Wall spans: heights, texture offsets, lighting, moving sectors and masked middle textures.

use super::*;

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
        [0, 0],
        [0, 0],
        [true; 2],
        start,
        end,
        &sides,
        &sectors,
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &FlatCatalog::default(),
        &mut vertices,
        &mut indices,
        &mut materials,
        &mut batches,
        &mut Vec::new(),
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
fn missing_step_textures_project_adjacent_planes_and_keep_transfer_owner() {
    let wall = LumpName::parse("WALLA").unwrap();
    let floor = LumpName::parse("BACKFLR").unwrap();
    let ceiling = LumpName::parse("BACKCEL").unwrap();
    let sides = [
        MapSidedef {
            sector: 0,
            x_offset: 0,
            y_offset: 0,
            upper: None,
            lower: None,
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
            floor_height: 0,
            ceiling_height: 128,
            floor_flat: None,
            ceiling_flat: None,
            light_level: 192,
            special: 0,
            tag: 0,
        },
        MapSector {
            floor_height: 32,
            ceiling_height: 96,
            floor_flat: Some(floor),
            ceiling_flat: Some(ceiling),
            light_level: 128,
            special: 0,
            tag: 0,
        },
    ];
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags: 0,
        special: 0,
        tag: 0,
    };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut materials = Vec::new();
    let mut batches = Vec::new();
    let mut floor_batches = Vec::new();
    append_line_walls(
        (0, line),
        [0, 0],
        [0, 0],
        [true; 2],
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        &sides,
        &sectors,
        &BTreeSet::new(),
        &BTreeSet::from([1]),
        None,
        &TextureRules::classic().switches,
        &flat_catalog(&["BACKFLR", "BACKCEL"]),
        &mut vertices,
        &mut indices,
        &mut materials,
        &mut batches,
        &mut floor_batches,
        &texture_catalog(),
    )
    .unwrap();

    assert_eq!(vertices.len(), 8);
    assert_eq!(indices.len(), 12);
    assert_eq!(
        materials,
        [
            SceneMaterial { name: floor, kind: SceneMaterialKind::Flat },
            SceneMaterial { name: ceiling, kind: SceneMaterialKind::Flat },
        ]
    );
    assert!(vertices[..4].iter().all(|vertex| {
        vertex
            .texture_anchor
            .is_some_and(|anchor| anchor.plane == ScenePlane::floor(1))
            && vertex.light
                == VertexLight { sector: 1, surface: SurfaceKind::Plane }
    }));
    assert!(vertices[4..].iter().all(|vertex| {
        vertex
            .texture_anchor
            .is_some_and(|anchor| anchor.plane == ScenePlane::ceiling(1))
            && vertex.light
                == VertexLight { sector: 1, surface: SurfaceKind::Plane }
    }));
    assert_eq!(floor_batches.len(), 1);
    assert_eq!(floor_batches[0].sector, 1);
    assert_eq!(floor_batches[0].batch, 0);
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
            [0, 0],
            [0, 0],
            [true; 2],
            start,
            end,
            &[side(0, 16), side(1, 16)],
            &[sector(front_floor), sector(back_floor)],
            &BTreeSet::new(),
            &BTreeSet::new(),
            None,
            &TextureRules::classic().switches,
            &FlatCatalog::default(),
            &mut vertices,
            &mut Vec::new(),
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
    let changing_floors = BTreeSet::new();
    let mut flat_batches = Vec::new();
    let mut builder = WallBuilder {
        vertices: &mut vertices,
        indices: &mut indices,
        materials: &mut materials,
        batches: &mut batches,
        textures: &textures,
        flats: &FlatCatalog::default(),
        floor_batches: &mut flat_batches,
        sectors: &sectors,
        moving: &moving,
        changing_floors: &changing_floors,
        sky: None,
        line: 0,
        switch_part: None,
        pending_switch: None,
        scroll_rate: 0,
        masked_steps: 0,
        faced: true,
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
            [0, 0],
            [0, 0],
            [true; 2],
            redlink_resources::MapVertex { x: 0.0, y: 0.0 },
            redlink_resources::MapVertex { x: end.0, y: end.1 },
            &[side(0), side(1)],
            &sectors,
            &BTreeSet::new(),
            &BTreeSet::new(),
            None,
            &TextureRules::classic().switches,
            &FlatCatalog::default(),
            &mut vertices,
            &mut Vec::new(),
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
            [0, 0],
            [0, 0],
            [true; 2],
            start,
            end,
            &sides,
            &sectors,
            moving,
            &BTreeSet::new(),
            None,
            &TextureRules::classic().switches,
            &FlatCatalog::default(),
            &mut vertices,
            &mut Vec::new(),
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
    let resolved =
        |vertex: &SceneVertex| vertex.resolve(&opened, 41.0).unwrap();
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
    assert_eq!(upper[0].resolve(&overshoot, 41.0).unwrap().0, 128.0);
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
        &std::collections::BTreeMap::new(),
        &BTreeSet::new(),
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
            vertex.resolve(&heights, 41.0),
            Some((vertex.position.y, vertex.uv[1]))
        );
    }
    assert_eq!(scene.vertices[0].resolve(&[], 41.0), None);
}

/// Vertices of a two-sided line between sector 0 and sector 1 whose front
/// side carries the fixture's 64-unit-high texture as its middle, upper and
/// lower texture.
fn masked_line(
    sectors: &[MapSector; 2],
    flags: u32,
    y_offset: i32,
    moving: &BTreeSet<usize>,
) -> Vec<SceneVertex> {
    masked_line_with(sectors, flags, y_offset, moving, true)
}

/// As [`masked_line`]; without `walls` the front side has only the middle
/// texture.
fn masked_line_with(
    sectors: &[MapSector; 2],
    flags: u32,
    y_offset: i32,
    moving: &BTreeSet<usize>,
    walls: bool,
) -> Vec<SceneVertex> {
    let wall = LumpName::parse("WALLA").unwrap();
    let side = |sector, middle: Option<LumpName>| MapSidedef {
        sector,
        x_offset: 0,
        y_offset,
        upper: middle.filter(|_| walls),
        lower: middle.filter(|_| walls),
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
        [0, 0],
        [0, 0],
        [true; 2],
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 128.0, y: 64.0 },
        &[side(0, Some(wall)), side(1, None)],
        sectors,
        moving,
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &FlatCatalog::default(),
        &mut vertices,
        &mut Vec::new(),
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
    let masked: Vec<_> =
        vertices.iter().filter(|vertex| vertex.masked.is_some()).collect();
    assert_eq!(masked.len(), 4, "one quad, on the side with the texture");
    [0, 2].map(|corner| (masked[corner].position.y, masked[corner].uv[1]))
}

/// As [`masked_extent`], resolved at `sectors`' heights for an eye at
/// height `eye`.
fn masked_extent_seen_from(
    sectors: &[MapSector; 2],
    vertices: &[SceneVertex],
    eye: f32,
) -> [(f32, f32); 2] {
    let heights = sectors.map(|sector| {
        [sector.floor_height as f32, sector.ceiling_height as f32]
    });
    let masked: Vec<_> =
        vertices.iter().filter(|vertex| vertex.masked.is_some()).collect();
    [0, 2]
        .map(|corner| masked[corner].resolve(heights.as_flattened(), eye))
        .map(Option::unwrap)
}

/// Whether `vertices` hold a masked quad.
fn has_masked(vertices: &[SceneVertex]) -> bool {
    vertices.iter().any(|vertex| vertex.masked.is_some())
}

#[test]
fn masked_middle_texture_is_drawn_once_inside_the_opening() {
    let still = BTreeSet::new();
    // A different light marks both planes, so they clip the texture.
    let tall =
        [bounds(0, 200), MapSector { light_level: 160, ..bounds(0, 200) }];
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
    // A positive offset pushes the top into the ceiling, which clips it
    // while the eye is below that ceiling.
    let pushed = masked_line(&tall, 0, 16, &still);
    assert_eq!(
        masked_extent_seen_from(&tall, &pushed, 41.0),
        [(152.0, 1.0), (200.0, 0.25)]
    );
    assert_eq!(
        masked_extent_seen_from(&tall, &pushed, 241.0),
        [(152.0, 1.0), (216.0, 0.0)]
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
    let closed =
        [bounds(0, 128), MapSector { light_level: 160, ..bounds(0, 0) }];
    assert!(!has_masked(&masked_line(&closed, 0, 0, &BTreeSet::new())));

    // Beside a sector that can move, the closed opening keeps its quad.
    let vertices: Vec<_> = masked_line(&closed, 0, 0, &BTreeSet::from([1]))
        .into_iter()
        .filter(|vertex| vertex.masked.is_some())
        .collect();
    assert_eq!(masked_extent(&vertices), [(0.0, 0.0), (0.0, 0.0)]);
    let resolve = |heights: &[f32; 4]| {
        [0, 2].map(|corner| vertices[corner].resolve(heights, 41.0).unwrap())
    };
    // [floor, ceiling] of both sectors: the door sector opens to 100.
    assert_eq!(resolve(&[0.0, 128.0, 0.0, 100.0]), [(36.0, 1.0), (100.0, 0.0)]);
    assert_eq!(resolve(&[0.0, 128.0, 0.0, 40.0]), [(0.0, 0.625), (40.0, 0.0)]);
    // Planes that passed each other collapse the texture.
    assert_eq!(resolve(&[0.0, 128.0, 0.0, -8.0]), [(0.0, 0.0), (0.0, 0.0)]);
    assert!(vertices[0].resolve(&[0.0, 128.0], 41.0).is_none());
}

#[test]
fn a_side_without_lower_or_upper_texture_clips_by_its_own_planes() {
    let still = BTreeSet::new();
    // The side's sector spans 8 to 104; the other side's floor is at 103.
    // As in a classic force field, the lower-unpegged texture is moved down
    // to the side's own floor, and only a lower wall would clip it.
    let field = [bounds(8, 104), bounds(103, 104)];
    assert_eq!(
        masked_extent(&masked_line_with(&field, 0x10, -95, &still, false)),
        [(8.0, 1.0), (72.0, 0.0)]
    );
    // A lower wall clips it to the opening, where none of it is left.
    assert!(!has_masked(&masked_line(&field, 0x10, -95, &still)));
    // Likewise the side's own ceiling, without an upper texture.
    let low_ceiling = [bounds(0, 128), bounds(0, 64)];
    assert_eq!(
        masked_extent(&masked_line_with(&low_ceiling, 0, 16, &still, false)),
        [(16.0, 1.0), (80.0, 0.0)]
    );
    // A sector one unit tall beside a taller one, as in Eternal Doom MAP28:
    // its own ceiling clips only an eye below it, or as sky.
    let field = [bounds(-24, -23), bounds(-24, 96)];
    let mut vertices = masked_line_with(&field, 0, 64, &still, false);
    assert_eq!(
        masked_extent_seen_from(&field, &vertices, 17.0),
        [(-23.0, 1.0), (41.0, 0.0)]
    );
    for vertex in &mut vertices {
        if let Some(edge) = &mut vertex.masked {
            edge.sky_ceiling = true;
        }
    }
    assert_eq!(
        masked_extent_seen_from(&field, &vertices, 17.0),
        [(-23.0, 1.0), (-23.0, 1.0)]
    );
    // Closed by the other side's planes, the texture still collapses.
    let shut = [bounds(8, 104), bounds(104, 104)];
    assert!(!has_masked(&masked_line_with(&shut, 0x10, -95, &still, false)));
}

#[test]
fn a_masked_texture_between_identical_planes_hangs_its_full_height() {
    let still = BTreeSet::new();
    // A self-referencing sector one unit tall, as in fake force fields:
    // nothing is marked, so the lower-unpegged texture hangs below the floor.
    let thin = [bounds(207, 208), bounds(207, 208)];
    assert_eq!(
        masked_extent(&masked_line(&thin, 0x10, -64, &still)),
        [(143.0, 1.0), (207.0, 0.0)]
    );
    // Equal floors still clip once the light differs on one side, while the
    // eye is above them.
    let lit =
        [bounds(207, 208), MapSector { light_level: 160, ..bounds(207, 208) }];
    let marked = masked_line(&lit, 0x10, -64, &still);
    assert_eq!(
        masked_extent_seen_from(&lit, &marked, 248.0),
        [(207.0, 0.0), (207.0, 0.0)]
    );
    assert_eq!(
        masked_extent_seen_from(&lit, &marked, 100.0),
        [(143.0, 1.0), (207.0, 0.0)]
    );
    // A closed opening clips even identical planes.
    let shut = [bounds(208, 208), bounds(208, 208)];
    assert!(!has_masked(&masked_line(&shut, 0x10, -64, &still)));
}

#[test]
fn only_a_two_sided_middle_texture_cuts_out_transparent_texels() {
    let wall = LumpName::parse("WALLA").unwrap();
    let side = |sector, lower, middle| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower,
        middle,
    };
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: Some(1),
        flags: 0,
        special: 0,
        tag: 0,
    };
    let mut materials = Vec::new();
    append_line_walls(
        (0, line),
        [0, 0],
        [0, 0],
        [true; 2],
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 128.0, y: 0.0 },
        &[side(0, Some(wall), Some(wall)), side(1, None, None)],
        &[bounds(0, 128), bounds(32, 128)],
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &FlatCatalog::default(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut materials,
        &mut Vec::new(),
        &mut Vec::new(),
        &texture_catalog(),
    )
    .unwrap();
    assert_eq!(
        materials,
        [
            SceneMaterial { name: wall, kind: SceneMaterialKind::Wall },
            SceneMaterial { name: wall, kind: SceneMaterialKind::MaskedWall },
        ]
    );
}
