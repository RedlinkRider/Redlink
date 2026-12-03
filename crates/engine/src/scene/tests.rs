use redlink_resources::{
    FlatCatalog, LumpName, MapLinedef, MapSector, MapSidedef, ResourceStore,
};
use std::collections::BTreeSet;

use super::planes::{append_plane, plane_surface, subsector_sector};
use super::sky::classic_sky_texture;
use super::switches::{WallPart, switch_part};
use super::walls::{PendingSwitch, WallBuilder, WallSpan};
use super::*;

mod planes;
mod sky;
mod textures;
mod walls;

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

    let start = crate::level::player_one_start(&map).unwrap();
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
