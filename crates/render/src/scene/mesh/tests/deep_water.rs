//! What a lake beside a shore shows from above, inside and below.

use super::textures::texture_catalog_with;
use super::*;

const SHORE: usize = 0;
const LAKE: usize = 1;
const CONTROL: usize = 2;
/// The seen sector of the lake.
const SEEN: usize = 3;

/// Floor, ceiling and their flats, and the light, of the three sectors.
type Sector = (i16, i16, &'static str, &'static str, i16);
const SHORE_AT: Sector = (0, 128, "SAND", "F_SKY1", 200);
const LAKE_AT: Sector = (-64, 192, "SURFACE", "F_SKY1", 160);
const CONTROL_AT: Sector = (-8, 128, "BED", "UNDER", 90);

/// The heights of the three sectors, as the live table has them.
fn heights() -> Vec<f32> {
    [SHORE_AT, LAKE_AT, CONTROL_AT]
        .iter()
        .flat_map(|&(floor, ceiling, ..)| [floor.into(), ceiling.into()])
        .collect()
}

fn lights() -> Vec<i32> {
    [SHORE_AT, LAKE_AT, CONTROL_AT].map(|sector| sector.4.into()).to_vec()
}

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// The shore at x 0 to 64 and the lake at x 64 to 128, with a texture on both
/// sides of the step between them.
fn scene(traits: SurfaceTraits) -> MapScene {
    let shorts = |values: &[i16]| -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    };
    let side = |sector: i16, lower: &[u8; 8]| {
        let mut side = [0_u8; 30];
        side[4..12].copy_from_slice(b"-\0\0\0\0\0\0\0");
        side[12..20].copy_from_slice(lower);
        side[20..28].copy_from_slice(b"-\0\0\0\0\0\0\0");
        side[28..].copy_from_slice(&sector.to_le_bytes());
        side
    };
    let (none, wall) = (b"-\0\0\0\0\0\0\0", b"WALLA\0\0\0");
    let sidedefs = [side(0, wall), side(1, wall), side(1, none)].concat();
    let vertices = [0, 0, 64, 0, 128, 0, 128, 64, 64, 64, 0, 64];
    // Clockwise, so that the rooms lie on the right. Line 6 parts them, with
    // the shore in front.
    let ends = [[1, 0], [2, 1], [3, 2], [4, 3], [5, 4], [0, 5], [4, 1]];
    let fronts = [0, 2, 2, 2, 0, 0, 0];
    let linedefs: Vec<_> = ends
        .iter()
        .zip(fronts)
        .enumerate()
        .flat_map(|(line, (&[start, end], front))| {
            let (flags, back) =
                if line == 6 { (TWO_SIDED as i16, 1) } else { (0, -1) };
            [start, end, flags, 0, 0, front, back]
        })
        .collect();
    let segs: Vec<_> = [(0, 0), (6, 0), (4, 0), (5, 0), (1, 0), (2, 0), (3, 0)]
        .into_iter()
        .chain([(6, 1)])
        .flat_map(|(line, direction): (i16, i16)| {
            let [mut start, mut end] = ends[line as usize];
            if direction == 1 {
                (start, end) = (end, start);
            }
            [start, end, 0, line, direction, 0]
        })
        .collect();
    let node = [64, 0, 0, 64, 0, 0, 0, 0, 0, 0, 0, 0, i16::MIN + 1, i16::MIN];
    let sectors: Vec<u8> = [SHORE_AT, LAKE_AT, CONTROL_AT]
        .iter()
        .flat_map(|&(floor, ceiling, below, above, light)| {
            let mut sector = [0_u8; 26];
            sector[..4].copy_from_slice(&shorts(&[floor, ceiling]));
            sector[4..4 + below.len()].copy_from_slice(below.as_bytes());
            sector[12..12 + above.len()].copy_from_slice(above.as_bytes());
            sector[20..22].copy_from_slice(&light.to_le_bytes());
            sector
        })
        .collect();
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &shorts(&linedefs)),
        ("SIDEDEFS", &sidedefs),
        ("VERTEXES", &shorts(&vertices)),
        ("SEGS", &shorts(&segs)),
        ("SSECTORS", &shorts(&[4, 0, 4, 4])),
        ("NODES", &shorts(&node)),
        ("SECTORS", &sectors),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("lake.wad", bytes).unwrap();
    let id = store.find_map(name("MAP01")).unwrap();
    build_map_scene(
        &store.decode_map(id).unwrap(),
        &texture_catalog_with(&["WALLA", "SKY1"]),
        &flat_catalog(&["SAND", "SURFACE", "BED", "UNDER", "F_SKY1"]),
        &TextureRules::classic(),
        &SurfaceTraits { deep_water: [(LAKE, CONTROL)].into(), ..traits },
    )
    .unwrap()
}

/// Every plane that shows over the lake from `view`: its height, flat and
/// light, floors first.
fn lake_planes(scene: &MapScene, view: WaterView) -> Vec<(f32, String, i32)> {
    let (mut heights, mut lights) = (heights(), lights());
    scene.add_deep_water(view, &mut heights, &mut lights);
    let flats = |plane: ScenePlane| {
        let (_, _, floor, ceiling, _) =
            [SHORE_AT, LAKE_AT, CONTROL_AT][plane.sector];
        Some(name(match plane.kind {
            PlaneKind::Floor => floor,
            PlaneKind::Ceiling => ceiling,
        }))
    };
    let mut materials = Vec::new();
    scene.batch_materials(0.0, view, |_| false, flats, &mut materials);
    let mut planes = Vec::new();
    for (batch, &material) in scene.batches.iter().zip(&materials) {
        let first = batch.first_index as usize;
        let indices = &scene.indices[first..][..batch.index_count as usize];
        let of_lake = indices
            .iter()
            .map(|&index| scene.vertices[index as usize])
            .find(|vertex| vertex.owner == SurfaceOwner::Subsector(1));
        let Some(vertex) = of_lake else { continue };
        let y = heights[vertex.height.plane.height_index()];
        let hidden = match vertex.height.limit {
            HeightLimit::Past(limit) => {
                let limit = heights[limit.height_index()];
                match vertex.height.plane.kind {
                    PlaneKind::Floor => y >= limit,
                    PlaneKind::Ceiling => y <= limit,
                }
            }
            _ => false,
        };
        if !hidden {
            let flat = scene.materials[material].name.as_str().to_owned();
            planes.push((
                vertex.height.plane.kind,
                (y, flat, lights[vertex.light.sector]),
            ));
        }
    }
    planes.sort_by_key(|(kind, _)| *kind);
    planes.into_iter().map(|(_, plane)| plane).collect()
}

#[test]
fn each_view_shows_its_planes_flats_and_light() {
    let scene = scene(SurfaceTraits::default());
    let plane = |y, flat: &str, light| (y, flat.to_owned(), light);
    // The lake's own sky is drawn at the highest ceiling around, in any light.
    assert_eq!(
        lake_planes(&scene, WaterView::Between),
        [plane(-8.0, "SURFACE", 160), plane(192.0, "SKY1", 160)]
    );
    assert_eq!(
        lake_planes(&scene, WaterView::Below),
        [plane(-64.0, "BED", 90), plane(-8.0, "UNDER", 90)]
    );
    assert_eq!(
        lake_planes(&scene, WaterView::Above),
        [plane(128.0, "BED", 90), plane(192.0, "UNDER", 90)]
    );
}

#[test]
fn walls_end_at_the_surface() {
    let scene = scene(SurfaceTraits::default());
    let step: BTreeSet<_> = scene
        .vertices
        .iter()
        .filter(|vertex| vertex.owner == SurfaceOwner::Line(6))
        .filter(|vertex| vertex.light.surface == SurfaceKind::BrightWall)
        .filter(|vertex| vertex.light.sector == SEEN)
        .map(|vertex| vertex.height.plane)
        .collect();
    // The step up from the lake to the shore stands on what the lake shows.
    let expected = [ScenePlane::floor(SHORE), ScenePlane::floor(SEEN)];
    assert_eq!(step, expected.into());
}

#[test]
fn the_eye_is_under_water_up_to_the_surface_of_its_own_sector() {
    let scene = scene(SurfaceTraits::default());
    let view = |sector, eye| scene.water_view(sector, eye, &heights());
    assert_eq!(view(LAKE, -8.0), WaterView::Below);
    assert_eq!(view(LAKE, -7.9), WaterView::Between);
    assert_eq!(view(LAKE, 127.9), WaterView::Between);
    assert_eq!(view(LAKE, 128.0), WaterView::Above);
    assert_eq!(view(SHORE, -20.0), WaterView::Between);
    assert_eq!(view(CONTROL, -20.0), WaterView::Between);
}

#[test]
fn a_surface_that_would_be_sky_shows_the_other_flat() {
    let water = DeepWater::new(&[(LAKE, CONTROL)].into(), &BTreeMap::new(), 3);
    let flat = |sky| {
        move |plane: ScenePlane| {
            Some(name(if plane == sky { SKY_FLAT } else { "BED" }))
        }
    };
    let shown = |plane, view, sky| water.flat(plane, view, flat(sky)).unwrap();
    let (floor, ceiling) = (ScenePlane::floor, ScenePlane::ceiling);
    for (plane, view, sky, expected) in [
        (ceiling(SEEN), WaterView::Below, ceiling(CONTROL), "BED"),
        (floor(SEEN), WaterView::Above, floor(CONTROL), "BED"),
        (ceiling(SEEN), WaterView::Above, ceiling(CONTROL), SKY_FLAT),
        (ceiling(SEEN), WaterView::Between, ceiling(LAKE), SKY_FLAT),
        (ceiling(CONTROL), WaterView::Below, ceiling(CONTROL), SKY_FLAT),
    ] {
        assert_eq!(shown(plane, view, sky).as_str(), expected, "{plane:?}");
    }
}

#[test]
fn a_placed_flat_scrolls_from_its_place_and_shows_in_the_water() {
    let placed = TextureShift { offset: [8.0, -4.0], angle: 0.5 };
    let plane = |sector| ScenePlane { sector, kind: PlaneKind::Floor };
    let scene = scene(SurfaceTraits {
        placed: [(plane(CONTROL), placed)].into(),
        scrolling: [ScrollingSurface::Plane(plane(SHORE))].into(),
        deep_water: [(LAKE, CONTROL)].into(),
        ..SurfaceTraits::default()
    });
    let moved = [SHORE, CONTROL]
        .map(|sector| (ScrollingSurface::Plane(plane(sector)), [1.0, 2.0]));
    let mut table = Vec::new();
    scene.texture_scrolls(moved, WaterView::Above, &mut table);
    let shift = |sector| {
        let entry = scene
            .scroll_entries
            .get(&ScrollingSurface::Plane(plane(sector)))?;
        table.get(*entry as usize).copied()
    };
    let scrolled = TextureShift { offset: [9.0, -2.0], ..placed };
    assert_eq!(
        shift(SHORE),
        Some(TextureShift { offset: [1.0, 2.0], angle: 0.0 })
    );
    assert_eq!(shift(CONTROL), Some(scrolled));
    assert_eq!(shift(LAKE), None);
    assert_eq!(shift(SEEN), Some(scrolled));
}
