//! Sky texture selection, sky planes, sky groups and the sky above walls.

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
fn the_sky_material_is_the_one_sky_surfaces_use() {
    let build = |wad: Vec<u8>| {
        let mut resources = ResourceStore::new();
        resources.mount_wad_bytes("scene.wad", wad).unwrap();
        let id = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
        build_map_scene(
            &resources.decode_map(id).unwrap(),
            &resources.decode_wall_textures().unwrap(),
            &FlatCatalog::default(),
            &BTreeSet::new(),
            &TextureRules::classic(),
        )
        .unwrap()
    };
    // Without its sky texture in use, a scene has no sky material.
    assert_eq!(build(simple_map()).sky_material, None);
    // E1M1's sky is SKY1; a wall showing it shares the sky's material.
    let mut wad = simple_map();
    for at in 0..wad.len() - 5 {
        if &wad[at..at + 5] == b"WALLA" {
            wad[at..at + 5].copy_from_slice(b"SKY1\0");
        }
    }
    let scene = build(wad);
    assert_eq!(scene.sky_material, Some(0));
    assert_eq!(scene.materials[0].name.as_str(), "SKY1");
}
