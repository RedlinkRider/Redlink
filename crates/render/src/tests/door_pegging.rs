//! The texture rows drawn on the walls of a moving door.
//!
//! The expected rows are worked out here from the original's pegging rules
//! in `R_StoreWallRange`. They never use `SceneVertex::resolve`, the CPU
//! twin of the vertex shader this test checks.

use std::collections::BTreeSet;

use redlink_resources::{FlatCatalog, LumpName, ResourceStore};

use crate::mesh::{MapScene, SurfaceTraits, TextureRules, build_map_scene};
use crate::{
    CameraPose, MaterialTexels, RendererSelection, SceneAssets, SurfaceSize,
};

type Renderer = crate::Renderer<'static>;

const UPPER_UNPEGGED: i16 = 0x08;
const LOWER_UNPEGGED: i16 = 0x10;
const TWO_SIDED: i16 = 0x04;
/// Flags of the door face in each room, so a part that reads the other
/// part's flag is noticed.
const FACE_FLAGS: [i16; 4] =
    [0, UPPER_UNPEGGED, LOWER_UNPEGGED, UPPER_UNPEGGED | LOWER_UNPEGGED];

/// Rows of both textures. Each row has a palette index of its own.
const TEXTURE_HEIGHT: i16 = 128;
const DOOR_FIRST_INDEX: u8 = 0;
const TRACK_FIRST_INDEX: u8 = 128;
const ROW_OFFSET: i16 = 5;

const ROOM_WIDTH: i16 = 128;
const ROOM_SPACING: i16 = 512;
const ROOM_CEILING: i16 = 136;
const DOOR_DEPTH: i16 = 32;
/// Live floor and ceiling of the door. No two planes a texture may hang
/// from are a multiple of the texture height apart, which would hide a
/// wrong choice between them.
const CLOSED: [i16; 2] = [24, 24];
const PARTLY_OPEN: [i16; 2] = [24, 68];
const FULLY_OPEN: [i16; 2] = [24, 132];
const FLOOR_LOWERED: [i16; 2] = [16, 100];

const SURFACE: SurfaceSize = SurfaceSize::new(640, 480);
const EYE_HEIGHT: i16 = ROOM_CEILING / 2;
const VIEW_DISTANCE: i16 = 120;

fn shorts(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn name8(name: &str) -> [u8; 8] {
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    encoded
}

fn wad(lumps: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut contents = Vec::<u8>::new();
    let mut directory = Vec::new();
    for (name, data) in lumps {
        directory.extend((12 + contents.len() as i32).to_le_bytes());
        directory.extend((data.len() as i32).to_le_bytes());
        directory.extend(name8(name));
        contents.extend(data);
    }
    let mut bytes = b"PWAD".to_vec();
    bytes.extend((lumps.len() as i32).to_le_bytes());
    bytes.extend((12 + contents.len() as i32).to_le_bytes());
    bytes.extend(contents);
    bytes.extend(directory);
    bytes
}

/// A picture one column wide whose rows count up from `first_index`.
fn picture(first_index: u8) -> Vec<u8> {
    let mut bytes = shorts(&[1, TEXTURE_HEIGHT, 0, 0, 12, 0]);
    bytes.extend([0, TEXTURE_HEIGHT as u8, 0]);
    bytes.extend((0..TEXTURE_HEIGHT as u8).map(|row| first_index + row));
    bytes.extend([0, 0xFF]);
    bytes
}

/// Defines the textures `DOOR` and `TRACK` from patches 0 and 1.
fn texture_definitions() -> Vec<u8> {
    let mut bytes = shorts(&[2, 0, 12, 0, 44, 0]);
    for (patch, name) in ["DOOR", "TRACK"].into_iter().enumerate() {
        bytes.extend(name8(name));
        bytes.extend(shorts(&[0, 0, 1, TEXTURE_HEIGHT, 0, 0, 1]));
        bytes.extend(shorts(&[0, 0, patch as i16, 0, 0]));
    }
    bytes
}

fn sidedef(sector: i16, [upper, lower, middle]: [&str; 3]) -> Vec<u8> {
    let mut bytes = shorts(&[0, ROW_OFFSET]);
    for name in [upper, lower, middle] {
        bytes.extend(name8(name));
    }
    bytes.extend(shorts(&[sector]));
    bytes
}

/// One room for each of [`FACE_FLAGS`], with a door in its north wall. The
/// west track of each door is pegged and the east one lower-unpegged.
///
/// Room `n` is sector `2 n` and its door sector `2 n + 1`.
fn door_map() -> Vec<u8> {
    let [mut vertices, mut linedefs, mut sidedefs, mut sectors] =
        [const { Vec::new() }; 4];
    for (index, face_flags) in (0_i16..).zip(FACE_FLAGS) {
        let west = index * ROOM_SPACING;
        let east = west + ROOM_WIDTH;
        let (south, north) = (-2 * ROOM_WIDTH, DOOR_DEPTH);
        for [x, y] in [
            [west, south],
            [west, 0],
            [west, north],
            [east, north],
            [east, 0],
            [east, south],
        ] {
            vertices.extend(shorts(&[x, y]));
        }
        let (room, door) = (2 * index, 2 * index + 1);
        let track = ["-", "-", "TRACK"];
        for (side, (start, end, flags, sector, textures, back)) in (0_i16..)
            .zip([
                (0, 1, 0, room, track, -1),
                (1, 2, 0, door, track, -1),
                (2, 3, 0, door, track, -1),
                (3, 4, LOWER_UNPEGGED, door, track, -1),
                (4, 5, 0, room, track, -1),
                (5, 0, 0, room, track, -1),
                (1, 4, face_flags | TWO_SIDED, room, ["DOOR", "DOOR", "-"], 7),
            ])
        {
            let vertex = index * 6;
            let first_side = index * 8;
            let back = if back < 0 { back } else { first_side + back };
            linedefs.extend(shorts(&[
                vertex + start,
                vertex + end,
                flags,
                0,
                0,
                first_side + side,
                back,
            ]));
            sidedefs.extend(sidedef(sector, textures));
        }
        sidedefs.extend(sidedef(door, ["-"; 3]));
        for [floor, ceiling] in [[0, ROOM_CEILING], CLOSED] {
            sectors.extend(shorts(&[floor, ceiling]));
            sectors.extend([name8("-"), name8("-")].concat());
            sectors.extend(shorts(&[255, 0, 0]));
        }
    }
    let mut patch_names = shorts(&[2, 0]);
    patch_names.extend([name8("PATCHA"), name8("PATCHB")].concat());
    wad(&[
        ("E1M1", vec![]),
        ("THINGS", vec![]),
        ("LINEDEFS", linedefs),
        ("SIDEDEFS", sidedefs),
        ("VERTEXES", vertices),
        ("SEGS", vec![]),
        ("SSECTORS", vec![]),
        ("NODES", vec![]),
        ("SECTORS", sectors),
        ("REJECT", vec![]),
        ("BLOCKMAP", vec![]),
        ("PNAMES", patch_names),
        ("TEXTURE1", texture_definitions()),
        ("P_START", vec![]),
        ("PATCHA", picture(DOOR_FIRST_INDEX)),
        ("PATCHB", picture(TRACK_FIRST_INDEX)),
        ("P_END", vec![]),
    ])
}

/// The scene of [`door_map`], built with every door closed, and its assets.
///
/// Every light row shows palette index `i` as the colour `[i, 255 - i,
/// 128]`, so light and distance don't change what a pixel tells.
fn door_scene() -> (MapScene, SceneAssets) {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("doors.wad", door_map()).unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();
    let textures = resources.decode_wall_textures().unwrap();
    let moving = (0..FACE_FLAGS.len()).map(|room| 2 * room + 1).collect();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &TextureRules::classic(),
        &SurfaceTraits { moving, ..SurfaceTraits::default() },
    )
    .unwrap();
    let materials = scene
        .materials
        .iter()
        .map(|material| {
            MaterialTexels::from_image(textures.get(material.name).unwrap())
        })
        .collect::<Vec<_>>();
    let light_row = (0..=u8::MAX).flat_map(|index| [index, !index, 128, 255]);
    let assets = SceneAssets {
        materials,
        high_resolution: vec![None; scene.materials.len()],
        translucency: vec![None; scene.materials.len()],
        skies: vec![None; scene.materials.len()],
        colormap: light_row.collect::<Vec<_>>().repeat(32),
        colormap_rows: 32,
        view_palettes: Vec::new(),
    };
    (scene, assets)
}

fn plane_heights(door: [i16; 2]) -> Vec<f32> {
    [[0, ROOM_CEILING], door]
        .concat()
        .repeat(FACE_FLAGS.len())
        .into_iter()
        .map(f32::from)
        .collect()
}

/// The height and palette index of each pixel in the middle column of a
/// level view from `(x, y)` onto a wall [`VIEW_DISTANCE`] away. The index is
/// `None` where no wall was drawn.
fn wall_column(
    renderer: &mut Renderer,
    [x, y]: [i16; 2],
    angle: f64,
) -> Vec<(f32, Option<u8>)> {
    let pose = CameraPose::from_map(
        f64::from(x),
        f64::from(y),
        f64::from(EYE_HEIGHT),
        angle.to_radians(),
        0.0,
    )
    .unwrap();
    renderer.set_camera_pose(pose, 0).unwrap();
    let [_, tangent] = renderer.scene_view_tangents();
    let half_height = tangent * f32::from(VIEW_DISTANCE);
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    pixels
        .chunks_exact(shot.width as usize)
        .enumerate()
        .map(|(row, pixels)| {
            let down = (row as f32 + 0.5) / shot.height as f32;
            let height =
                f32::from(EYE_HEIGHT) + half_height * (1.0 - 2.0 * down);
            let [red, green, blue, _] = pixels[pixels.len() / 2];
            (height, (green == !red && blue == 128).then_some(red))
        })
        .collect()
}

/// A wall part the original draws from `bottom` to `top`, with the top of
/// its texture at `texture_top` before the row offset.
#[derive(Debug)]
struct Part {
    bottom: i16,
    top: i16,
    texture_top: i16,
    first_index: u8,
}

impl Part {
    /// Palette index drawn at `height`, which lies inside the part.
    fn index_at(&self, height: f32) -> u8 {
        let row = f32::from(self.texture_top + ROW_OFFSET) - height;
        self.first_index + row.rem_euclid(f32::from(TEXTURE_HEIGHT)) as u8
    }
}

/// The lower and upper wall of a door face seen from its room.
fn face_parts(flags: i16, [floor, ceiling]: [i16; 2]) -> [Part; 2] {
    let lower_unpegged = flags & LOWER_UNPEGGED != 0;
    let upper_unpegged = flags & UPPER_UNPEGGED != 0;
    [
        Part {
            bottom: 0,
            top: floor,
            texture_top: if lower_unpegged { ROOM_CEILING } else { floor },
            first_index: DOOR_FIRST_INDEX,
        },
        Part {
            bottom: ceiling,
            top: ROOM_CEILING,
            texture_top: if upper_unpegged {
                ROOM_CEILING
            } else {
                ceiling + TEXTURE_HEIGHT
            },
            first_index: DOOR_FIRST_INDEX,
        },
    ]
}

/// The one-sided wall of a door track.
fn track_part(flags: i16, [floor, ceiling]: [i16; 2]) -> Part {
    let lower_unpegged = flags & LOWER_UNPEGGED != 0;
    Part {
        bottom: floor,
        top: ceiling,
        texture_top: if lower_unpegged {
            floor + TEXTURE_HEIGHT
        } else {
            ceiling
        },
        first_index: TRACK_FIRST_INDEX,
    }
}

/// Checks that `column` shows each part over its whole height, and its
/// texture nowhere else.
fn check_column(column: &[(f32, Option<u8>)], parts: &[Part], view: &str) {
    let mut seen = BTreeSet::new();
    for &(height, drawn) in column {
        // Planes lie at whole heights, so texel and wall edges do too.
        if !(0.2..0.8).contains(&height.rem_euclid(1.0)) {
            continue;
        }
        let part = parts.iter().find(|part| {
            (f32::from(part.bottom)..f32::from(part.top)).contains(&height)
        });
        if let Some(part) = part {
            let expected = Some(part.index_at(height));
            assert_eq!(drawn, expected, "{view}, height {height}, {part:?}");
            seen.insert(height.floor() as i16);
        } else {
            let textures = parts.iter().map(|part| part.first_index);
            let first = drawn.map(|index| index & TRACK_FIRST_INDEX);
            assert!(
                textures.into_iter().all(|texture| first != Some(texture)),
                "{view}, height {height}: drawn outside its wall"
            );
        }
    }
    let covered: i16 = parts.iter().map(|part| part.top - part.bottom).sum();
    assert_eq!(seen.len(), covered as usize, "{view}: every row is sampled");
}

#[test]
fn door_walls_show_the_rows_their_pegging_gives_while_the_door_moves() {
    let mut renderer =
        match Renderer::new_headless(SURFACE, RendererSelection::Auto) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return;
            }
        };
    eprintln!("drawn by {}", renderer.adapter());
    renderer.set_screen_blocks(12);
    let (scene, assets) = door_scene();
    let lights = [255; 2 * FACE_FLAGS.len()];
    renderer
        .upload_map_scene(&scene, &assets, &plane_heights(CLOSED), &lights)
        .unwrap();

    for door in [CLOSED, PARTLY_OPEN, FULLY_OPEN, FLOOR_LOWERED] {
        renderer.set_plane_heights(&plane_heights(door)).unwrap();
        for (room, flags) in (0_i16..).zip(FACE_FLAGS) {
            let west = room * ROOM_SPACING;
            let middle = west + ROOM_WIDTH / 2;
            let face =
                wall_column(&mut renderer, [middle, -VIEW_DISTANCE], 90.0);
            let view = format!("door {door:?}, face with flags {flags:#x}");
            check_column(&face, &face_parts(flags, door), &view);
        }
        let inside = DOOR_DEPTH / 2;
        for (flags, x, angle) in [
            (0, VIEW_DISTANCE, 180.0),
            (LOWER_UNPEGGED, ROOM_WIDTH - VIEW_DISTANCE, 0.0),
        ] {
            let track = wall_column(&mut renderer, [x, inside], angle);
            let view = format!("door {door:?}, track with flags {flags:#x}");
            check_column(&track, &[track_part(flags, door)], &view);
        }
    }
}
