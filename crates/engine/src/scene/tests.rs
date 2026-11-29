use redlink_resources::{LumpName, ResourceStore};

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
    sidedef[28..30].copy_from_slice(&0_u16.to_le_bytes());
    let mut sector = vec![0; 26];
    sector[0..2].copy_from_slice(&0_i16.to_le_bytes());
    sector[2..4].copy_from_slice(&128_i16.to_le_bytes());

    wad(&[
        ("E1M1", b""),
        ("THINGS", &things),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ])
}

#[test]
fn builds_one_sided_wall_and_player_camera() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("scene.wad", simple_map()).unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();

    let scene = build_map_scene(&map).unwrap();
    assert_eq!(scene.vertices.len(), 4);
    assert_eq!(scene.indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(scene.vertices[0].position, Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(scene.vertices[2].position, Vec3::new(64.0, 128.0, 0.0));
    assert_eq!(scene.camera.position, Vec3::new(16.0, 41.0, -32.0));
    assert!(scene.camera.forward.abs_diff_eq(Vec3::NEG_Z, 0.000_001));
}

#[test]
fn two_sided_line_emits_only_height_differences() {
    let line = MapLinedef { start: 0, end: 1, front: Some(0), back: Some(1) };
    let start = redlink_resources::MapVertex { x: 0.0, y: 0.0 };
    let end = redlink_resources::MapVertex { x: 64.0, y: 0.0 };
    let sides = [MapSidedef { sector: 0 }, MapSidedef { sector: 1 }];
    let sectors = [
        MapSector { floor_height: 24, ceiling_height: 96 },
        MapSector { floor_height: 0, ceiling_height: 128 },
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    append_line_walls(
        line,
        start,
        end,
        &sides,
        &sectors,
        &mut vertices,
        &mut indices,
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

    assert_eq!(build_map_scene(&map), Err(SceneError::MissingPlayerStart));
}

#[test]
fn degenerate_spans_do_not_create_triangles() {
    let point = redlink_resources::MapVertex { x: 5.0, y: 5.0 };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    append_span(point, point, 0, 128, &mut vertices, &mut indices).unwrap();
    append_span(
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 1.0, y: 0.0 },
        64,
        64,
        &mut vertices,
        &mut indices,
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
