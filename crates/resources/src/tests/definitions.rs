use redlink_definitions::{CompatLevel, CompatibilityProfile, GameFamily};

use super::wall_textures::one_pixel_picture;
use super::*;

/// A NUL-padded nine-byte name field of a Boom definition lump.
fn definition_name(name: &str) -> [u8; 9] {
    let mut field = [0; 9];
    field[..name.len()].copy_from_slice(name.as_bytes());
    field
}

fn animated_record(kind: u8, last: &str, first: &str, tics: i32) -> Vec<u8> {
    let mut record = vec![kind];
    record.extend_from_slice(&definition_name(last));
    record.extend_from_slice(&definition_name(first));
    record.extend_from_slice(&tics.to_le_bytes());
    record
}

fn switch_record(first: &str, second: &str, game_version: i16) -> Vec<u8> {
    let mut record = definition_name(first).to_vec();
    record.extend_from_slice(&definition_name(second));
    record.extend_from_slice(&game_version.to_le_bytes());
    record
}

fn definition_store(name: &str, bytes: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("boom.wad", wad(&[(name, bytes)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn animated_lump_decodes_ranges_until_its_end_marker() {
    let mut bytes = animated_record(0, "NUKAGE3", "NUKAGE1", 8);
    // Any nonzero kind is a wall texture; later tools set hint bits.
    bytes.extend(animated_record(2, "wfall4", "wfall1", 2));
    bytes.push(0xFF);
    // Anything after the end marker is ignored.
    bytes.extend(animated_record(0, "IGNORED2", "IGNORED1", 8));
    let (store, id) = definition_store("ANIMATED", &bytes);
    let name = |name| LumpName::parse(name).unwrap();

    assert_eq!(
        store.decode_animated(id).unwrap(),
        [
            AnimatedDefinition {
                wall_texture: false,
                first: name("NUKAGE1"),
                last: name("NUKAGE3"),
                tics: 8,
            },
            AnimatedDefinition {
                wall_texture: true,
                first: name("WFALL1"),
                last: name("WFALL4"),
                tics: 2,
            },
        ]
    );
}

#[test]
fn switches_lump_decodes_pairs_until_its_end_record() {
    let mut bytes = switch_record("SW1BRCOM", "SW2BRCOM", 1);
    bytes.extend(switch_record("ZTARSWT1", "ZTARSWT2", 3));
    bytes.extend(switch_record("", "", 0));
    let (store, id) = definition_store("SWITCHES", &bytes);
    let name = |name| LumpName::parse(name).unwrap();

    assert_eq!(
        store.decode_switches(id).unwrap(),
        [
            SwitchDefinition {
                textures: [name("SW1BRCOM"), name("SW2BRCOM")],
                game_version: 1,
            },
            SwitchDefinition {
                textures: [name("ZTARSWT1"), name("ZTARSWT2")],
                game_version: 3,
            },
        ]
    );
}

#[test]
fn malformed_definition_lumps_are_errors_that_name_the_lump() {
    let unterminated = animated_record(0, "NUKAGE3", "NUKAGE1", 8);
    let mut truncated = unterminated.clone();
    truncated.extend_from_slice(&[1, b'A', b'B']);
    for bytes in [&unterminated[..], &truncated[..], &[][..]] {
        let (store, id) = definition_store("ANIMATED", bytes);
        let error = store.decode_animated(id).unwrap_err().to_string();
        assert!(error.contains("ANIMATED") && error.contains("boom.wad"));
    }

    // Both lumps refuse more records than any real lump holds.
    let mut flood = animated_record(0, "NUKAGE3", "NUKAGE1", 8).repeat(4097);
    flood.push(0xFF);
    let (store, id) = definition_store("ANIMATED", &flood);
    assert!(
        store.decode_animated(id).unwrap_err().to_string().contains("4096")
    );
    let mut flood = switch_record("SW1BRCOM", "SW2BRCOM", 1).repeat(4097);
    flood.extend(switch_record("", "", 0));
    let (store, id) = definition_store("SWITCHES", &flood);
    assert!(
        store.decode_switches(id).unwrap_err().to_string().contains("4096")
    );

    let missing_end = switch_record("SW1BRCOM", "SW2BRCOM", 1);
    let mut short = missing_end.clone();
    short.extend_from_slice(b"SW1");
    for bytes in [&missing_end[..], &short[..], &[][..]] {
        let (store, id) = definition_store("SWITCHES", bytes);
        let error = store.decode_switches(id).unwrap_err().to_string();
        assert!(error.contains("SWITCHES") && error.contains("boom.wad"));
    }
}

#[test]
fn switch_pairs_follow_the_profile_and_need_both_textures() {
    let mut lump = switch_record("LEVERUP", "LEVERDN", 3);
    lump.extend(switch_record("HALFUP", "HALFDN", 3));
    lump.extend(switch_record("", "", 0));
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "names.wad",
            wad(&[
                ("PNAMES", &pnames("PATCHA")),
                ("P_START", b""),
                ("PATCHA", &one_pixel_picture(3)),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    let present =
        ["SW1BRCOM", "SW2BRCOM", "SW1EXIT", "LEVERUP", "LEVERDN", "HALFUP"];
    for texture in present {
        let definition = texture_x(texture, 1);
        store
            .mount_wad_bytes(texture, wad(&[("TEXTURE1", &definition)]))
            .unwrap();
    }
    let textures = store.decode_wall_textures().unwrap();
    let pair = |names: [&str; 2]| names.map(|n| LumpName::parse(n).unwrap());
    let classic = pair(["SW1BRCOM", "SW2BRCOM"]);
    let boom = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    let doom = CompatibilityProfile::DEFAULT;

    // Without the lump every profile uses the classic list.
    for profile in [doom, boom] {
        assert_eq!(
            store.decode_switch_pairs(profile, &textures).unwrap(),
            [classic]
        );
    }

    store.mount_wad_bytes("boom.wad", wad(&[("SWITCHES", &lump)])).unwrap();
    assert_eq!(store.decode_switch_pairs(doom, &textures).unwrap(), [classic]);
    assert_eq!(
        store.decode_switch_pairs(boom, &textures).unwrap(),
        [pair(["LEVERUP", "LEVERDN"])]
    );
}
