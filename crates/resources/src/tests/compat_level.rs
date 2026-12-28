use redlink_definitions::{CompatLevel, CompatOption, CompatOptions};

use super::*;

/// One classic map with a line and a sector of the given specials.
fn map(name: &str, line: u16, sector: u16) -> Vec<(String, Vec<u8>)> {
    let mut linedef = vec![0; 14];
    linedef[6..8].copy_from_slice(&line.to_le_bytes());
    let mut sectors = vec![0; 26];
    sectors[22..24].copy_from_slice(&sector.to_le_bytes());
    [
        (name, vec![]),
        ("THINGS", vec![]),
        ("LINEDEFS", linedef),
        ("SIDEDEFS", vec![]),
        ("VERTEXES", vec![]),
        ("SECTORS", sectors),
    ]
    .map(|(name, bytes)| (name.to_owned(), bytes))
    .to_vec()
}

fn build(lumps: &[(String, Vec<u8>)]) -> Vec<u8> {
    let lumps: Vec<(&str, &[u8])> = lumps
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    wad(&lumps)
}

fn lump(name: &str, text: &str) -> (String, Vec<u8>) {
    (name.to_owned(), text.as_bytes().to_vec())
}

/// The level of `MAP01` with `lumps` as the only WAD, a PWAD.
fn level(lumps: &[(String, Vec<u8>)]) -> CompatLevel {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("test.wad", build(lumps)).unwrap();
    level_in(&store, "MAP01")
}

fn level_in(store: &ResourceStore, name: &str) -> CompatLevel {
    store.compat_level(store.find_map(LumpName::parse(name).unwrap()).unwrap())
}

#[test]
fn boom_specials_in_any_map_choose_boom_for_the_whole_wad() {
    assert_eq!(level(&map("MAP01", 141, 17)), CompatLevel::Doom19);
    for (line, sector) in [(242, 0), (0x4000, 0), (0, 0x80)] {
        let mut lumps = map("MAP01", 1, 9);
        lumps.extend(map("MAP05", line, sector));
        assert_eq!(level(&lumps), CompatLevel::Boom, "{line} {sector}");
    }
}

#[test]
fn a_declared_level_wins_over_the_maps() {
    for (text, expected) in [
        ("vanilla", CompatLevel::Doom19),
        (" Boom\r\n", CompatLevel::Boom),
        ("mbf", CompatLevel::Mbf),
        ("MBF21", CompatLevel::Mbf21),
    ] {
        for line in [1, 242] {
            let mut lumps = map("MAP01", line, 0);
            lumps.push(lump("COMPLVL", text));
            assert_eq!(level(&lumps), expected, "{text} {line}");
        }
    }
    // An unknown name leaves the choice to the maps.
    let mut lumps = map("MAP01", 242, 0);
    lumps.push(lump("COMPLVL", "nonsense"));
    assert_eq!(level(&lumps), CompatLevel::Boom);
}

#[test]
fn a_patch_of_version_2021_asks_for_mbf21_unless_the_wad_names_a_level() {
    for (patch, expected) in [
        ("Doom version = 2021\r\nPatch format = 6\r\n", CompatLevel::Mbf21),
        ("doom version=2021", CompatLevel::Mbf21),
        ("Doom version = 21\nPatch format = 6\n", CompatLevel::Boom),
    ] {
        let mut lumps = map("MAP01", 242, 0);
        lumps.push(lump("DEHACKED", patch));
        assert_eq!(level(&lumps), expected, "{patch}");
        lumps.push(lump("COMPLVL", "mbf"));
        assert_eq!(level(&lumps), CompatLevel::Mbf);
    }
}

#[test]
fn hexen_format_records_are_not_read_as_doom_ones() {
    let mut lumps = map("MAP01", 242, 0x80);
    lumps.push(lump("BEHAVIOR", ""));
    assert_eq!(level(&lumps), CompatLevel::Doom19);
}

#[test]
fn each_wad_keeps_its_own_level_and_the_base_iwad_stays_doom_19() {
    let mut iwad = build(&map("MAP01", 242, 0));
    iwad[..4].copy_from_slice(b"IWAD");
    let mut boom = map("MAP02", 0, 0);
    boom.push(lump("COMPLVL", "boom"));
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("base.wad", iwad).unwrap();
    store.mount_wad_bytes("boom.wad", build(&boom)).unwrap();
    store.mount_wad_bytes("plain.wad", build(&map("MAP03", 1, 0))).unwrap();

    assert_eq!(level_in(&store, "MAP01"), CompatLevel::Doom19);
    assert_eq!(level_in(&store, "MAP02"), CompatLevel::Boom);
    assert_eq!(level_in(&store, "MAP03"), CompatLevel::Doom19);
}

#[test]
fn an_options_lump_sets_the_known_rules_of_its_own_wad() {
    const TEXT: &str = "; comment\r\n[0-1(1)] comp_vile 1\r\n# comp_pain 1\r
comp_stairs      1\r\nComp_Zombie 0 trailing words\r\nmapcolor_back 1\r
comp_floors 7\r\ncomp_god\r\n\r\ncomp_telefrag 1\r\ncomp_telefrag 0\r
friend_distance 200\r\nFriend_Distance 1000";
    let mut lumps = map("MAP01", 1, 0);
    lumps.push(lump("OPTIONS", TEXT));
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("options.wad", build(&lumps)).unwrap();
    store.mount_wad_bytes("plain.wad", build(&map("MAP02", 1, 0))).unwrap();
    let mut boom = map("MAP03", 1, 0);
    boom.push(lump("COMPLVL", "boom"));
    store.mount_wad_bytes("boom.wad", build(&boom)).unwrap();
    let options = |name| {
        let map = store.find_map(LumpName::parse(name).unwrap()).unwrap();
        store.compat_options(map)
    };
    let expected = CompatOptions::default()
        .with(CompatOption::Stairs, true)
        .with(CompatOption::Zombie, false)
        .with(CompatOption::Telefrag, false)
        .with_friend_distance(200)
        .with_open_level();
    assert_eq!(options("MAP01"), expected);
    assert_eq!(options("MAP02"), CompatOptions::default().with_open_level());
    assert_eq!(options("MAP03"), CompatOptions::default());
}
