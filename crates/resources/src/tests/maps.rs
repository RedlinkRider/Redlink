use super::*;

fn classic_map(name: &str, vertexes: &[u8]) -> Vec<u8> {
    classic_map_with_things(name, vertexes, &[])
}

fn classic_map_with_things(
    name: &str,
    vertexes: &[u8],
    things: &[u8],
) -> Vec<u8> {
    wad(&[
        (name, b""),
        ("THINGS", things),
        ("LINEDEFS", b""),
        ("SIDEDEFS", b""),
        ("VERTEXES", vertexes),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", b""),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ])
}

#[test]
fn later_mount_replaces_a_complete_map_group() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("base.wad", classic_map("E1M1", &[1, 0, 2, 0]))
        .unwrap();
    let replacement = store
        .mount_wad_bytes(
            "episode.wad",
            classic_map("E1M1", &[3, 0, 4, 0, 5, 0, 6, 0]),
        )
        .unwrap();

    let id = store.find_map(LumpName::parse("e1m1").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();
    assert_eq!(id.mount(), replacement);
    assert_eq!(map.name(), "E1M1");
    assert_eq!(map.format(), MapFormat::Doom);
    assert_eq!(map.vertex_count(), 2);
    assert_eq!(map.linedef_count(), 0);
    assert_eq!(map.sector_count(), 0);
    assert_eq!(map.thing_count(), 0);
}

#[test]
fn decoded_map_things_preserve_normalized_spawn_flags() {
    let mut thing = Vec::new();
    thing.extend_from_slice(&12_i16.to_le_bytes());
    thing.extend_from_slice(&(-7_i16).to_le_bytes());
    thing.extend_from_slice(&90_u16.to_le_bytes());
    thing.extend_from_slice(&3001_u16.to_le_bytes());
    thing.extend_from_slice(&0x0019_u16.to_le_bytes());
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "thing-flags.wad",
            classic_map_with_things("E1M1", &[0, 0, 64, 0], &thing),
        )
        .unwrap();
    let map = store
        .decode_map(store.find_map(LumpName::parse("E1M1").unwrap()).unwrap())
        .unwrap();

    let decoded: Vec<_> = map.things().collect();
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].x, 12.0);
    assert_eq!(decoded[0].y, -7.0);
    assert_eq!(decoded[0].angle, 90);
    assert_eq!(decoded[0].type_id, 3001);
    assert_eq!(decoded[0].flags, 0x0019);
}

#[test]
fn map_data_is_not_merged_across_mounts() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("base.wad", classic_map("E1M1", &[1, 0, 2, 0]))
        .unwrap();
    store
        .mount_wad_bytes("other.wad", classic_map("E1M2", &[3, 0, 4, 0]))
        .unwrap();

    let first = store
        .decode_map(store.find_map(LumpName::parse("E1M1").unwrap()).unwrap())
        .unwrap();
    let second = store
        .decode_map(store.find_map(LumpName::parse("E1M2").unwrap()).unwrap())
        .unwrap();
    assert_eq!(first.name(), "E1M1");
    assert_eq!(second.name(), "E1M2");
    let names = store.map_names();
    let names: Vec<_> = names.iter().map(LumpName::as_str).collect();
    assert_eq!(names, ["E1M1", "E1M2"]);
}

#[test]
fn malformed_map_errors_identify_its_source_and_marker() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("broken-map.wad", classic_map("MAP01", &[0]))
        .unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();

    let error = store.decode_map(id).unwrap_err().to_string();
    assert!(error.contains("map MAP01"));
    assert!(error.contains("entry 0"));
    assert!(error.contains("broken-map.wad"));
    assert!(error.contains("VERTEXES"));
}

#[test]
fn binary_line_and_sector_tags_above_i16_max_still_match() {
    // Classic engines compare the raw 16-bit tag fields, so a line and a
    // sector that both store 0xFFFF or 0x8001 select each other.
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let mut linedefs = Vec::new();
    for tag in [0xFFFF_u16, 0x8001, 7] {
        linedefs.extend_from_slice(&[0, 0, 1, 0, 0, 0, 63, 0]);
        linedefs.extend_from_slice(&tag.to_le_bytes());
        linedefs.extend_from_slice(&[0, 0, 0xFF, 0xFF]);
    }
    let mut sectors = Vec::new();
    for tag in [0xFFFF_u16, 0x8001, 7] {
        let mut sector = [0; 26];
        sector[24..26].copy_from_slice(&tag.to_le_bytes());
        sectors.extend_from_slice(&sector);
    }
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &[0; 30]),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sectors),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();

    let line_tags: Vec<_> = map.linedefs().map(|line| line.tag).collect();
    let sector_tags: Vec<_> = map.sectors().map(|sector| sector.tag).collect();
    assert_eq!(line_tags, sector_tags);
    assert_eq!(line_tags, [0xFFFF, 0x8001, 7]);
}

#[test]
fn decoded_map_preserves_wall_material_metadata() {
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    // Special 117 (turbo door) with sector tag 9.
    let linedefs = [0, 0, 1, 0, 0x18, 0, 117, 0, 9, 0, 0, 0, 0xFF, 0xFF];
    let mut sidedef = vec![0; 30];
    sidedef[0..2].copy_from_slice(&12_i16.to_le_bytes());
    sidedef[2..4].copy_from_slice(&(-7_i16).to_le_bytes());
    sidedef[4..9].copy_from_slice(b"UPPER");
    sidedef[12..17].copy_from_slice(b"LOWER");
    sidedef[20..26].copy_from_slice(b"MIDDLE");
    let mut sector = vec![0; 26];
    sector[20..22].copy_from_slice(&144_i16.to_le_bytes());
    sector[22..24].copy_from_slice(&9_i16.to_le_bytes());
    sector[24..26].copy_from_slice(&7_i16.to_le_bytes());
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();
    let line = map.linedefs().next().unwrap();
    let side = map.sidedefs().next().unwrap();

    assert_eq!(line.flags, 0x18);
    assert_eq!((line.special, line.tag), (117, 9));
    let sector = map.sectors().next().unwrap();
    assert_eq!((sector.special, sector.tag), (9, 7));
    assert_eq!(sector.light_level, 144);
    assert!(!map.is_strife());
    assert_eq!((side.x_offset, side.y_offset), (12, -7));
    assert_eq!(side.upper.unwrap().as_str(), "UPPER");
    assert_eq!(side.lower.unwrap().as_str(), "LOWER");
    assert_eq!(side.middle.unwrap().as_str(), "MIDDLE");
}

#[test]
fn malformed_optional_blockmap_does_not_reject_map_geometry() {
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let linedefs = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF];
    let sidedef = vec![0; 30];
    let sector = vec![0; 26];
    let mut blockmap = Vec::new();
    for word in [0_i16, 0, 1, 1, 5, 0, -23_592, -1] {
        blockmap.extend_from_slice(&word.to_le_bytes());
    }
    let bytes = wad(&[
        ("MAP29", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", &blockmap),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("large-map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP29").unwrap()).unwrap();

    let map = store.decode_map(id).unwrap();
    assert_eq!(map.linedefs().count(), 1);
}

#[test]
fn thin_bsp_strip_stops_at_its_authored_end_walls() {
    // The top and bottom BSP branches leave a one-unit band. Its leaf segs
    // and child box cover x=0..8, but the original path has no X partitions.
    let vertices: Vec<_> = [[0_i16, 0], [8, 0], [8, 8], [0, 8], [1, 1], [7, 1]]
        .into_iter()
        .flatten()
        .flat_map(i16::to_le_bytes)
        .collect();
    let linedefs: Vec<_> = [
        [0_u16, 1, 4, 0, 0, 0, 1],
        [1, 2, 4, 0, 0, 0, 1],
        [3, 0, 4, 0, 0, 0, 1],
        [5, 4, 4, 0, 0, 2, 1],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let segs: Vec<_> = [
        [1_u16, 0, 0, 0, 1, 0],
        [4, 5, 0, 3, 1, 0],
        [0, 1, 0, 0, 0, 0],
        [5, 4, 0, 3, 0, 0],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let mut sidedefs = [0; 90];
    sidedefs[58] = 1;
    sidedefs[88] = 2;

    for right in [8, 9] {
        let nodes: Vec<_> = [
            [0_u16, 0, 8, 0, 0, 0, 0, 8, 1, 0, 0, right, 0x8001, 0x8000],
            [0, 1, 8, 0, 1, 0, 0, 8, 8, 1, 0, 8, 0, 0x8002],
        ]
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
        let data = wad(&[
            ("MAP01", b""),
            ("THINGS", b""),
            ("LINEDEFS", &linedefs),
            ("SIDEDEFS", &sidedefs),
            ("VERTEXES", &vertices),
            ("SEGS", &segs),
            ("SSECTORS", &[2, 0, 0, 0, 1, 0, 2, 0, 1, 0, 3, 0]),
            ("NODES", &nodes),
            ("SECTORS", &[0; 78]),
            ("REJECT", b""),
            ("BLOCKMAP", b""),
        ]);
        let mut store = ResourceStore::new();
        store.mount_wad_bytes("strip.wad", data).unwrap();
        let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
        let map = store.decode_map(id).unwrap();

        let nodes: Vec<_> = map.nodes().collect();
        let leaf_at = |x: f64| {
            let mut child = MapNodeChild::Node(nodes.len() - 1);
            while let MapNodeChild::Node(index) = child {
                let node = nodes[index];
                let side = (x - f64::from(node.x)) * f64::from(node.dy)
                    - (0.5 - f64::from(node.y)) * f64::from(node.dx);
                child = if side >= 0.0 { node.right } else { node.left };
            }
            child
        };
        assert_eq!(leaf_at(4.0), MapNodeChild::Subsector(0));
        if right == 8 {
            assert_eq!(leaf_at(-6.0), MapNodeChild::Subsector(4));
            assert_eq!(leaf_at(13.0), MapNodeChild::Subsector(3));
            assert_eq!(
                map.segs()
                    .skip(4)
                    .map(|seg| (seg.linedef, seg.direction))
                    .collect::<Vec<_>>(),
                [(Some(1), 0), (Some(2), 0)]
            );
        } else {
            assert_eq!(leaf_at(-6.0), MapNodeChild::Subsector(0));
            assert_eq!(leaf_at(13.0), MapNodeChild::Subsector(0));
            assert_eq!(map.subsectors().len(), 3);
        }
    }
}

#[test]
fn map_data_lists_the_records_in_decoded_order() {
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let linedefs = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF];
    let things = [12, 0, 0xF9, 0xFF, 90, 0, 1, 0, 7, 0];
    let mut blockmap = Vec::new();
    for word in [-8_i16, -16, 1, 1, 5, 0, 0, -1] {
        blockmap.extend_from_slice(&word.to_le_bytes());
    }
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", &things),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &[0; 30]),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &[0; 26]),
        ("REJECT", &[0x5A]),
        ("BLOCKMAP", &blockmap),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();

    let data = map.map_data();
    assert_eq!(data.name, "MAP01");
    assert_eq!((data.format, data.strife), (map.format(), map.is_strife()));
    assert_eq!(data.vertices, map.vertices().collect::<Vec<_>>());
    assert_eq!(data.linedefs, map.linedefs().collect::<Vec<_>>());
    assert_eq!(data.sidedefs, map.sidedefs().collect::<Vec<_>>());
    assert_eq!(data.sectors, map.sectors().collect::<Vec<_>>());
    assert_eq!(data.segs, map.segs().collect::<Vec<_>>());
    assert_eq!(data.subsectors, map.subsectors().collect::<Vec<_>>());
    assert_eq!(data.nodes, map.nodes().collect::<Vec<_>>());
    assert_eq!(data.things, map.things().collect::<Vec<_>>());
    assert_eq!(data.things.len(), 1);
    assert_eq!(data.reject, [0x5A]);
    assert_eq!(data.blockmap_origin, Some((-8, -16)));
}

#[test]
fn load_map_decodes_the_map_its_data_and_textures_in_stages() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "map.wad",
            classic_map_with_things("E1M1", &[1, 0, 2, 0], &[]),
        )
        .unwrap();
    store
        .mount_wad_bytes("palette.wad", wad(&[("PLAYPAL", &[9; 768])]))
        .unwrap();
    let (_, palette) = store.decode_game_palettes().unwrap();
    let mut stages = Vec::new();

    let loaded = store
        .load_map_with_status(
            LumpName::parse("E1M1").unwrap(),
            &palette,
            &mut |stage| {
                stages.push(stage);
            },
        )
        .unwrap();
    assert_eq!(stages, ["Parsing map", "Decoding map textures"]);
    assert_eq!(loaded.map.name(), "E1M1");
    assert_eq!(loaded.data, loaded.map.map_data());

    let missing = LumpName::parse("MAP01").unwrap();
    assert!(matches!(
        store.load_map(missing, &palette),
        Err(ResourceError::MissingMap(name)) if name == missing
    ));
}

/// The checksum of a map of one line, its lumps changed by `change`.
fn checksum_of(change: impl Fn(&mut [(&str, Vec<u8>)])) -> String {
    let le = |values: &[i16]| -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    };
    let mut side = le(&[0, 0]);
    side.extend([b'-', 0, 0, 0, 0, 0, 0, 0].repeat(3));
    side.extend(le(&[0]));
    let mut sector = le(&[0, 128]);
    sector.extend(b"FLAT\0\0\0\0FLAT\0\0\0\0");
    sector.extend(le(&[160, 0, 0]));
    let mut lumps = [
        ("E1M1", Vec::new()),
        ("THINGS", le(&[0, 0, 0, 1, 7])),
        ("LINEDEFS", le(&[0, 1, 1, 0, 0, 0, -1])),
        ("SIDEDEFS", side),
        ("VERTEXES", le(&[0, 0, 64, 0])),
        ("SEGS", Vec::new()),
        ("SSECTORS", Vec::new()),
        ("NODES", Vec::new()),
        ("SECTORS", sector),
        ("REJECT", Vec::new()),
        ("BLOCKMAP", Vec::new()),
    ];
    change(&mut lumps);
    let lumps: Vec<_> =
        lumps.iter().map(|(name, bytes)| (*name, &bytes[..])).collect();
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", wad(&lumps)).unwrap();
    let id = store.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    store.decode_map(id).unwrap().checksum()
}

#[test]
fn a_map_checksum_changes_with_the_map_but_not_with_its_nodes() {
    let original = checksum_of(|_| {});
    assert_eq!(original.len(), 32);
    for (lump, byte) in [(1, 0), (2, 6), (3, 0), (4, 4), (8, 0)] {
        let changed = checksum_of(|lumps| lumps[lump].1[byte] ^= 1);
        assert_ne!(changed, original, "lump {lump}");
    }
    let rebuilt = checksum_of(|lumps| {
        // Node builders append the vertices where they split lines.
        lumps[4].1.extend([32, 0, 0, 0]);
        lumps[9].1.push(0);
    });
    assert_eq!(rebuilt, original);
}
