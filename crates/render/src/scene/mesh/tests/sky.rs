//! Sky texture selection, sky planes, sky groups and the sky above walls.

use super::textures::texture_catalog_with;
use super::*;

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
}

#[test]
fn a_chosen_sky_texture_replaces_the_classic_one_if_it_is_mounted() {
    let name = |name| LumpName::parse(name).ok();
    let mounted = texture_catalog_with(&["SKY1", "OSKY50"]);
    let sky = |chosen| sky_texture("MAP01", chosen, &mounted);
    assert_eq!(sky(None), name("SKY1"));
    assert_eq!(sky(name("OSKY50")), name("OSKY50"));
    assert_eq!(sky(name("NOSUCH")), name("SKY1"));
    // A map whose sky texture is not mounted has no sky surfaces.
    assert_eq!(sky_texture("MAP12", None, &mounted), None);
}

static NO_OWN_SKIES: BTreeMap<usize, OwnSky> = BTreeMap::new();
static NO_MAPPED_SKIES: MappedSkies =
    MappedSkies { planes: BTreeMap::new(), flats: BTreeMap::new() };

/// A sky whose texture is the fixture catalog's only wall texture.
pub(super) fn fixture_sky(tops: &[Option<usize>]) -> Sky<'_> {
    Sky {
        flat: LumpName::parse(SKY_FLAT).unwrap(),
        texture: LumpName::parse("WALLA").unwrap(),
        tops,
        own: &NO_OWN_SKIES,
        mapped: &NO_MAPPED_SKIES,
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
    let (textures, flats) = (texture_catalog(), flat_catalog(&["FLOOR0"]));
    let pictures = Pictures { textures: &textures, flats: &flats };
    let sky_material =
        SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Wall };
    for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
        assert_eq!(
            plane_surface(sky.flat, kind, Some(sky), None, pictures),
            Some((sky_material, SurfaceKind::Sky))
        );
    }
    assert_eq!(
        plane_surface(sky.flat, PlaneKind::Ceiling, None, None, pictures),
        None
    );
    // A wall texture can be on a plane too; a name nothing has is no flat.
    for (name, found) in [("FLOOR0", true), ("WALLA", true), ("NONE", false)] {
        let name = LumpName::parse(name).unwrap();
        let material = SceneMaterial { name, kind: SceneMaterialKind::Flat };
        assert_eq!(
            plane_surface(name, PlaneKind::Floor, Some(sky), None, pictures),
            found.then_some((material, SurfaceKind::Plane))
        );
    }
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
        flags: TWO_SIDED,
        special: 0,
        tag: 0,
    };
    let vertices = WallFixture {
        sky_tops: Some(tops.to_vec()),
        ..WallFixture::new(&[side(0), side(back.unwrap_or(0))], sectors)
    }
    .walls(line, (64.0, 0.0))
    .vertices;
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
fn mutable_sky_floor_has_a_material_distinct_from_the_same_wall_texture() {
    let sky = fixture_sky(&[]);
    let (textures, flats) = (texture_catalog(), FlatCatalog::default());
    let sky_projection = crate::mesh::planes::changing_plane_material(
        sky.flat,
        Some(sky),
        None,
        Pictures { textures: &textures, flats: &flats },
    );
    assert_eq!(
        sky_projection,
        Some(SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Sky })
    );
    assert_ne!(
        sky_projection,
        Some(SceneMaterial {
            name: sky.texture,
            kind: SceneMaterialKind::Wall
        })
    );
}

#[test]
fn sky_closes_beside_a_ceiling_in_borrowed_light() {
    let sectors = [sky_sector(128), sky_sector(96), sky_sector(256)];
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
        back: Some(1),
        flags: TWO_SIDED,
        special: 0,
        tag: 0,
    };
    // Each side of the line closes with one quad, by its two lower corners.
    for (plane, corners) in [
        (ScenePlane::ceiling(1), 4),
        (ScenePlane::floor(1), 0),
        (ScenePlane::ceiling(2), 0),
    ] {
        let fixture = WallFixture {
            sky_tops: Some(vec![Some(2); 3]),
            deep_water: DeepWater::new(
                &BTreeMap::new(),
                &[(plane, 2)].into(),
                3,
            ),
            ..WallFixture::new(&[side(0), side(1)], &sectors)
        };
        let vertices = fixture.walls(line, (64.0, 0.0)).vertices;
        let closing = vertices.iter().filter(|vertex| {
            vertex.height.limit == HeightLimit::AtMost(ScenePlane::ceiling(2))
        });
        assert_eq!(closing.count(), corners, "{plane:?}");
    }
}

/// The sky that sidedef 1 gives sector 0, with entry 3 for its scrolling.
fn own_sky(mirrored: bool) -> BTreeMap<usize, OwnSky> {
    let side = |upper| MapSidedef {
        sector: 0,
        x_offset: 16,
        y_offset: -8,
        upper,
        lower: None,
        middle: None,
    };
    let name = LumpName::parse("WALLA").unwrap();
    let transfer = |sidedef| SkyTransfer { sidedef, mirrored };
    own_skies(
        // Sidedef 0 has no texture and sidedef 9 does not exist.
        &[(0, transfer(1)), (1, transfer(0)), (2, transfer(9))].into(),
        &[side(None), side(Some(name))],
        &texture_catalog(),
        &[(ScrollingSurface::Side(1), 3)].into(),
    )
}

#[test]
fn a_transferred_sky_has_the_texture_offsets_and_scrolling_of_its_side() {
    let skies = own_sky(false);
    assert_eq!(skies.keys().collect::<Vec<_>>(), [&0]);
    let kind = SceneMaterialKind::TransferredSky { mirrored: false };
    let sky = skies[&0];
    assert_eq!(sky.material.kind, kind);
    assert_eq!(sky.offsets, [16.0, -8.0]);
    assert_eq!(sky.scroll, TextureScroll { entry: Some(3), texture_width: 64 });
}

#[test]
fn bare_sky_sectors_take_over_a_connected_sky_of_the_same_texture() {
    let sky = own_sky(false)[&0];
    let turned = OwnSky { offsets: [64.0, 0.0], ..sky };
    let mut other = sky;
    other.material.name = LumpName::parse("OTHER").unwrap();
    // Sectors 0 to 5 are a row under the sky. Sector 6 has a roof, and sector
    // 7 behind it lies under the sky again.
    let tops = [0, 0, 0, 0, 0, 0].map(Some);
    let tops = [&tops[..], &[None, Some(7)]].concat();
    let links = [(0, 1), (2, 1), (2, 3), (4, 3), (4, 5), (5, 6), (6, 7)];
    let spread = |mut own: BTreeMap<_, _>| {
        spread_map_sky(&mut own, sky.material.name, &tops, &links);
        own
    };

    // Each takes the nearest, and a sky of its own stays.
    let own = spread([(0, sky), (3, turned), (4, other)].into());
    let expected = [(0, sky), (1, sky), (2, turned), (3, turned), (4, other)];
    assert_eq!(own, expected.into());
    // Another texture than the map's does not spread.
    assert_eq!(spread([(0, other)].into()), [(0, other)].into());
}

#[test]
fn every_sky_surface_of_a_sector_shows_the_sky_of_its_own() {
    let sectors = [sky_sector(128), sky_sector(256)];
    let side = MapSidedef {
        sector: 0,
        x_offset: 5,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    };
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: None,
        flags: 0,
        special: 0,
        tag: 0,
    };
    let own = own_sky(true);
    let fixture = WallFixture::new(&[side], &sectors);
    let inputs = SceneInputs {
        sky: Some(Sky { own: &own, ..fixture_sky(&[Some(1), Some(1)]) }),
        ..fixture.inputs()
    };
    let ends = WallEnds {
        left: MapVertex { x: 0.0, y: 0.0 },
        right: MapVertex { x: 64.0, y: 0.0 },
    };
    let side = WallSide { faced: true, ..WallSide::default() };
    let line =
        WallLine { index: 0, linedef: line, ends, front: side, back: side };
    let mut mesh = MeshBuffers::default();
    append_line_walls(&line, &[], &inputs, &mut mesh).unwrap();
    // The gap above the wall.
    assert_eq!(mesh.materials, [own[&0].material]);
    assert_eq!(mesh.vertices.len(), 4);
    for vertex in &mesh.vertices {
        assert_eq!(vertex.light.surface, SurfaceKind::Sky);
        assert_eq!(vertex.uv, [16.0, -8.0]);
        assert_eq!(vertex.scroll, own[&0].scroll);
    }

    let sky = inputs.sky.unwrap();
    for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
        assert_eq!(
            plane_surface(
                sky.flat,
                kind,
                Some(sky),
                sky.own(ScenePlane { sector: 0, kind }),
                inputs.pictures
            ),
            Some((own[&0].material, SurfaceKind::Sky))
        );
    }
}

#[test]
fn mapped_flats_show_skies_of_their_own_on_floors_and_ceilings() {
    let name = |name| LumpName::parse(name).unwrap();
    let textures = texture_catalog_with(&["SKY1", "SKY2", "SKY3"]);
    let flats = flat_catalog(&["F_TWO", "F_THREE", "F_LOST", "FLOOR0"]);
    let sector = |floor, ceiling| MapSector {
        floor_flat: Some(name(floor)),
        ceiling_flat: Some(name(ceiling)),
        ..bounds(0, 128)
    };
    let mut sectors = [
        sector("F_TWO", "F_THREE"),
        sector("FLOOR0", SKY_FLAT),
        sector("F_LOST", "F_TWO"),
    ];
    let mapped = MappedSkies::take_from(
        &mut sectors,
        &[
            (name("F_TWO"), name("SKY2")),
            (name("F_THREE"), name("SKY3")),
            (name("F_LOST"), name("NOSUCH")),
        ]
        .into(),
        &textures,
    );
    let tops = sky_group_tops(&sectors, [(0, 1), (1, 2)].into_iter());
    assert_eq!(tops, [Some(0); 3]);

    // A line gives sector 0 a sky, which only `F_SKY1` would show.
    let own = own_sky(false);
    let texture = name("SKY1");
    let sky = Sky { texture, own: &own, mapped: &mapped, ..fixture_sky(&tops) };
    let pictures = Pictures { textures: &textures, flats: &flats };
    let shown = |plane: ScenePlane| {
        let sector = sectors[plane.sector];
        let flat = match plane.kind {
            PlaneKind::Floor => sector.floor_flat,
            PlaneKind::Ceiling => sector.ceiling_flat,
        };
        let own = sky.own(plane);
        let flat = flat.unwrap();
        let (material, surface) =
            plane_surface(flat, plane.kind, Some(sky), own, pictures).unwrap();
        (material.name.to_string(), surface == SurfaceKind::Sky)
    };
    for (plane, texture, is_sky) in [
        (ScenePlane::floor(0), "SKY2", true),
        (ScenePlane::ceiling(0), "SKY3", true),
        (ScenePlane::floor(1), "FLOOR0", false),
        (ScenePlane::ceiling(1), "SKY1", true),
        (ScenePlane::floor(2), "F_LOST", false),
        (ScenePlane::ceiling(2), "SKY2", true),
    ] {
        assert_eq!(shown(plane), (texture.to_owned(), is_sky), "{plane:?}");
    }

    // A plane that changes finds the sky by the flat it gets.
    let fixture = WallFixture::new(&[], &sectors);
    let inputs = SceneInputs { sky: Some(sky), pictures, ..fixture.inputs() };
    let mut mesh = MeshBuffers::default();
    let plane = ScenePlane::floor(1);
    mesh.plane_batches.push(ScenePlaneBatch { plane, batch: 0, own_sky: None });
    let materials = add_plane_materials(&inputs, &mut mesh);
    let kind = SceneMaterialKind::Sky;
    for (flat, texture) in
        [("F_TWO", "SKY2"), ("F_THREE", "SKY3"), (SKY_FLAT, "SKY1")]
    {
        assert_eq!(
            mesh.materials[materials[&name(flat)]],
            SceneMaterial { name: name(texture), kind }
        );
    }
}
