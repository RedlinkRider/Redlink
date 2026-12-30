use redlink_resources::{
    FlatCatalog, LumpName, MapLinedef, MapSector, MapSidedef, ResourceStore,
};
use std::collections::BTreeSet;

use super::planes::{DrawnPlane, append_plane, plane_surface};
use super::sky::{classic_sky_texture, sky_texture, spread_map_sky};
use super::switches::{WallPart, switch_part};
use super::walls::{PendingSwitch, TWO_SIDED, WallBuilder, WallSpan};
use super::*;

mod deep_water;
mod leaves;
mod pegging;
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

fn flat_catalog(names: &[&str]) -> FlatCatalog {
    let flat = vec![0_u8; 64 * 64];
    let mut lumps = vec![("F_START", &[][..])];
    lumps.extend(names.iter().map(|name| (*name, flat.as_slice())));
    lumps.push(("F_END", &[]));
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("flats.wad", wad(&lumps)).unwrap();
    resources.decode_flats().unwrap()
}

/// The surroundings of a line whose walls a test builds.
struct WallFixture {
    sidedefs: Vec<MapSidedef>,
    sectors: Vec<MapSector>,
    textures: WallTextureCatalog,
    flats: FlatCatalog,
    sky_tops: Option<Vec<Option<usize>>>,
    moving: BTreeSet<usize>,
    changing_planes: BTreeSet<ScenePlane>,
    scroll_entries: BTreeMap<ScrollingSurface, u32>,
    deep_water: DeepWater,
}

impl WallFixture {
    fn new(sidedefs: &[MapSidedef], sectors: &[MapSector]) -> Self {
        Self {
            sidedefs: sidedefs.to_vec(),
            sectors: sectors.to_vec(),
            textures: texture_catalog(),
            flats: FlatCatalog::default(),
            sky_tops: None,
            moving: BTreeSet::new(),
            changing_planes: BTreeSet::new(),
            scroll_entries: BTreeMap::new(),
            deep_water: DeepWater::default(),
        }
    }

    fn inputs(&self) -> SceneInputs<'_> {
        SceneInputs {
            vertices: &[],
            sidedefs: &self.sidedefs,
            sectors: &self.sectors,
            pictures: Pictures { textures: &self.textures, flats: &self.flats },
            sky: self.sky_tops.as_deref().map(sky::fixture_sky),
            moving: &self.moving,
            changing_planes: &self.changing_planes,
            scroll_entries: &self.scroll_entries,
            deep_water: &self.deep_water,
            sector_colormaps: false,
        }
    }

    /// Walls of `linedef` from (0, 0) to `end`.
    fn walls(&self, linedef: MapLinedef, end: (f64, f64)) -> MeshBuffers {
        let mut mesh = MeshBuffers::default();
        self.append_walls((0, linedef), end, &mut mesh);
        mesh
    }

    fn append_walls(
        &self,
        (index, linedef): (usize, MapLinedef),
        end: (f64, f64),
        mesh: &mut MeshBuffers,
    ) -> Option<PendingSwitch> {
        let side = WallSide { faced: true, ..WallSide::default() };
        let line = WallLine {
            index,
            linedef,
            ends: WallEnds {
                left: MapVertex { x: 0.0, y: 0.0 },
                right: MapVertex { x: end.0, y: end.1 },
            },
            front: side,
            back: side,
        };
        let switches = TextureRules::classic().switches;
        append_line_walls(&line, &switches, &self.inputs(), mesh).unwrap()
    }
}

#[test]
fn builds_one_sided_wall_with_its_scroll_entry() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("scene.wad", simple_map()).unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();

    let textures = resources.decode_wall_textures().unwrap();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &TextureRules::classic(),
        &SurfaceTraits {
            scrolling: [ScrollingSurface::Side(0)].into(),
            ..SurfaceTraits::default()
        },
    )
    .unwrap();
    assert_eq!(scene.vertices.len(), 4);
    assert!(scene.vertices.iter().all(|vertex| {
        vertex.scroll == TextureScroll { entry: Some(0), texture_width: 64 }
    }));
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
}

#[test]
fn builds_scene_without_a_player_start() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes("scene.wad", simple_map_with_things(&[]))
        .unwrap();
    let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let map = resources.decode_map(id).unwrap();
    let textures = resources.decode_wall_textures().unwrap();
    let scene = build_map_scene(
        &map,
        &textures,
        &FlatCatalog::default(),
        &TextureRules::classic(),
        &SurfaceTraits::default(),
    )
    .unwrap();
    assert_eq!(scene.vertices.len(), 4);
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
