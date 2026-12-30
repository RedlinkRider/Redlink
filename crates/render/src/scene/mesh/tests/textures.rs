//! Texture animation, switches and the rules that choose them.

use super::*;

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
        clusters: Vec::new(),
        animations,
        switches: Vec::new(),
        blend_order: crate::BlendOrder::default(),
        step_edges: Vec::new(),
        plane_batches: Vec::new(),
        plane_materials: Default::default(),
        placed: Default::default(),
        scroll_entries: Default::default(),
        deep_water: DeepWater::default(),
        water_sky_tops: Vec::new(),
        sector_colormaps: false,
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
        Pictures { textures: &texture_catalog(), flats: &flats },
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
            Pictures { textures: &texture_catalog(), flats: &flats },
            &TextureRules::classic().animations
        )
        .is_empty()
    );
    assert_eq!(unused.len(), 1);
}

#[test]
fn a_range_animates_on_surfaces_of_the_other_kind_too() {
    let textures = texture_catalog_with(&["SLADRIP1", "SLADRIP3", "NUKAGE3"]);
    let flats = flat_catalog(&["NUKAGE1", "NUKAGE3"]);
    let wall = |name| SceneMaterial {
        kind: SceneMaterialKind::Wall,
        ..flat_material(name)
    };
    let animate = |mut materials: Vec<SceneMaterial>| {
        animation::add_animations(
            &mut materials,
            Pictures { textures: &textures, flats: &flats },
            &TextureRules::classic().animations,
        );
        materials
    };
    assert_eq!(
        animate(vec![wall("NUKAGE1"), flat_material("SLADRIP3")]),
        [
            wall("NUKAGE1"),
            flat_material("SLADRIP3"),
            flat_material("SLADRIP1"),
            wall("NUKAGE3"),
        ]
    );
    // On a wall this name is the texture, which has no range.
    assert_eq!(animate(vec![wall("NUKAGE3")]), [wall("NUKAGE3")]);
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
        scene.batch_materials(
            tics / 35.0,
            WaterView::Between,
            |_| false,
            |_| None,
            &mut out,
        );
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
    scene.batch_materials(
        0.0,
        WaterView::Between,
        |_| false,
        |_| None,
        &mut out,
    );
    assert_eq!(out, [2, 3, 1]);
}

/// A catalog defining each of `names` as a one-patch 64x64 texture.
pub(super) fn texture_catalog_with(names: &[&str]) -> WallTextureCatalog {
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
    let mut fixture = WallFixture::new(&[side], &[bounds(0, 128)]);
    fixture.textures = texture_catalog_with(&["WALLA", "SW1BRCOM", "SW2BRCOM"]);
    let mut mesh =
        MeshBuffers { indices: vec![0; 12], ..MeshBuffers::default() };
    let pending = fixture.append_walls((0, line), (64.0, 0.0), &mut mesh);

    // The pressed look is a material of the scene although no wall uses it.
    let wall = |name| SceneMaterial { name, kind: SceneMaterialKind::Wall };
    assert_eq!(
        mesh.materials,
        [wall(name("SW2BRCOM")), wall(name("SW1BRCOM"))]
    );
    assert_eq!(
        pending,
        Some(PendingSwitch { first_index: 12, toggled_material: 0 })
    );

    // A line whose pressed texture is not mounted has no switch surface.
    fixture.textures = texture_catalog_with(&["WALLA", "SW1BRCOM"]);
    let pending = fixture.append_walls(
        (0, line),
        (64.0, 0.0),
        &mut MeshBuffers::default(),
    );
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
        scene.batch_materials(
            0.0,
            WaterView::Between,
            |line| Some(line) == toggled_line,
            |_| None,
            &mut out,
        );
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
        Pictures { textures: &texture_catalog(), flats: &flats },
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
        scene.batch_materials(
            tics / 35.0,
            WaterView::Between,
            |_| false,
            |_| None,
            &mut out,
        );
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
fn supplied_definition_lumps_replace_the_classic_lists() {
    let name = |name| LumpName::parse(name).unwrap();
    let animated = [AnimatedDefinition {
        wall_texture: true,
        first: name("GLOW1"),
        last: name("GLOW4"),
        tics: 7,
    }];
    let switches = vec![[name("LEVERUP"), name("LEVERDN")]];
    let classic = TextureRules::classic();
    let boom =
        TextureRules::with_definitions(Some(&animated), switches.clone());
    assert_eq!(
        boom.animations,
        [AnimatedRange {
            kind: SceneMaterialKind::Wall,
            first: name("GLOW1"),
            last: name("GLOW4"),
            seconds_per_frame: 0.2,
        }]
    );
    assert_eq!(boom.switches, switches);

    // Without an ANIMATED lump the classic ranges stay.
    let only_switches = TextureRules::with_definitions(None, switches);
    assert_eq!(only_switches.animations, classic.animations);
    assert_eq!(only_switches.switches, boom.switches);
}

#[test]
fn floor_transfer_updates_only_the_target_and_uses_its_animation() {
    let name = |name| LumpName::parse(name).unwrap();
    let flat = |name| SceneMaterial { name, kind: SceneMaterialKind::Flat };
    let old = name("OLD");
    let new = name("NEW1");
    let mut scene = scene_with(
        vec![flat(old), flat(new), flat(name("NEW2"))],
        &[0, 0],
        vec![SceneAnimation {
            frames: vec![1, 2],
            first_position: 0,
            seconds_per_frame: 0.25,
        }],
    );
    let changing = ScenePlane::ceiling(5);
    scene.plane_batches.push(ScenePlaneBatch {
        plane: changing,
        batch: 0,
        own_sky: None,
    });
    scene.plane_materials.insert(new, 1);
    let mut out = Vec::new();
    scene.batch_materials(
        0.25,
        WaterView::Between,
        |_| false,
        |plane| (plane == changing).then_some(new),
        &mut out,
    );
    assert_eq!(out, [2, 0]);
}
