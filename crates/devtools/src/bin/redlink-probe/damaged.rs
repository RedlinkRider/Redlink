//! Damaged maps: Freedoom's MAP01 with one lump broken each time, and how
//! far each gets through mounting, decoding and building the level.

use std::fmt::Write as _;

use redlink_definitions::GameDefinitions;
use redlink_engine::{
    CompatibilityProfile, PlayerBody, RuntimeLevel, SkillLevel,
};
use redlink_resources::{DecodedMap, LumpName, ResourceStore};

use super::Probe;
use redlink_devtools::DevToolError;

/// Bytes of one classic BSP node record.
const NODE_BYTES: usize = 28;

/// A named lump of a WAD being built.
type Lump = (String, Vec<u8>);

pub(super) fn damaged(probe: &Probe) -> Result<String, DevToolError> {
    let iwad = probe.wads.join("freedoom2.wad");
    let mut store = ResourceStore::new();
    store.mount_wad_path(&iwad)?;
    let Ok(map) = LumpName::parse("MAP01") else { return Ok(String::new()) };
    let Some(marker) = store.find_map(map) else { return Ok(String::new()) };
    let decoded = store.decode_map(marker)?;
    let lumps: Vec<Lump> = std::iter::once(("MAP01".to_owned(), Vec::new()))
        .chain(
            decoded
                .source_lumps()
                .map(|lump| (lump.name().to_owned(), lump.bytes().to_vec())),
        )
        .collect();
    let mut text = String::new();
    for (label, lumps) in cases(&lumps) {
        let mut store = ResourceStore::new();
        store.mount_wad_path(&iwad)?;
        let outcome = match store.mount_wad_bytes("bad.wad", pack(&lumps)) {
            Err(error) => format!("mount {error}"),
            Ok(_) => build(&store, map),
        };
        let _ = writeln!(text, "{label}: {outcome}");
    }
    Ok(text)
}

/// The intact map and each damaged copy, labelled.
fn cases(lumps: &[Lump]) -> Vec<(&'static str, Vec<Lump>)> {
    let edit = |name: &str, change: &dyn Fn(&mut Vec<u8>)| {
        let mut copy = lumps.to_vec();
        for (lump, bytes) in &mut copy {
            if lump == name {
                change(bytes);
            }
        }
        copy
    };
    let nodes = lumps
        .iter()
        .find(|(name, _)| name == "NODES")
        .map_or(0, |(_, bytes)| bytes.len() / NODE_BYTES);
    let last = nodes.saturating_sub(1);
    let last_node = u16::try_from(last).unwrap_or(u16::MAX);
    let mut cases = vec![("intact", lumps.to_vec())];
    for (label, at, value) in [
        ("root child self", last * NODE_BYTES + 24, last_node),
        ("child out of range", 24, 0x7fff),
        ("subsector out of range", 26, 0xffff),
        ("loop", 24, last_node),
        ("child to sibling", 26, 0),
        ("first node right", 24, 1),
    ] {
        cases.push((label, edit("NODES", &|bytes| set_u16(bytes, at, value))));
    }
    let cut = |bytes: &mut Vec<u8>, length: usize| bytes.truncate(length);
    cases.extend([
        (
            "nodes cut",
            edit("NODES", &|bytes| {
                cut(bytes, bytes.len().saturating_sub(NODE_BYTES));
            }),
        ),
        ("nodes empty", edit("NODES", &|bytes| bytes.clear())),
        (
            "ssectors seg out",
            edit("SSECTORS", &|bytes| set_u16(bytes, 2, 0x7000)),
        ),
        ("segs line out", edit("SEGS", &|bytes| set_u16(bytes, 6, 0x7000))),
        (
            "sidedef sector out",
            edit("SIDEDEFS", &|bytes| set_u16(bytes, 28, 0x7000)),
        ),
        ("no things", edit("THINGS", &|bytes| bytes.clear())),
        ("blockmap cut", edit("BLOCKMAP", &|bytes| cut(bytes, 10))),
        ("reject cut", edit("REJECT", &|bytes| cut(bytes, 3))),
    ]);
    cases
}

/// Writes `value` at `at`, if the lump is long enough.
fn set_u16(bytes: &mut [u8], at: usize, value: u16) {
    if let Some(field) = bytes.get_mut(at..at + 2) {
        field.copy_from_slice(&value.to_le_bytes());
    }
}

/// How far `map` gets: decoding, building the level, and spawning.
fn build(store: &ResourceStore, map: LumpName) -> String {
    let Some(marker) = store.find_map(map) else {
        return "no map".to_owned();
    };
    let decoded: DecodedMap = match store.decode_map(marker) {
        Ok(decoded) => decoded,
        Err(error) => return format!("decode {error}"),
    };
    let textures = match store.decode_wall_textures() {
        Ok(textures) => textures,
        Err(error) => return format!("textures {error}"),
    };
    let profile = CompatibilityProfile::DEFAULT;
    let switch_pairs = match store.decode_switch_pairs(profile, &textures) {
        Ok(pairs) => pairs,
        Err(error) => return format!("switches {error}"),
    };
    match RuntimeLevel::from_map_data(
        &decoded.map_data(),
        profile,
        GameDefinitions::builtin(),
        &|name| textures.side_height(name),
        &switch_pairs,
    ) {
        Err(error) => format!("runtime {error} | {error:?}"),
        Ok(mut level) => {
            level.start_new_game(SkillLevel::from_number(3));
            let spawn = PlayerBody::spawn(&level).map(|body| body.position());
            format!("ok {spawn:?} {:?}", level.kill_totals())
        }
    }
}

/// A PWAD holding `lumps`: header, data, then the directory.
fn pack(lumps: &[Lump]) -> Vec<u8> {
    let length = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    let data: usize = lumps.iter().map(|(_, bytes)| bytes.len()).sum();
    let mut wad = b"PWAD".to_vec();
    wad.extend(length(lumps.len()).to_le_bytes());
    wad.extend(length(12 + data).to_le_bytes());
    for (_, bytes) in lumps {
        wad.extend_from_slice(bytes);
    }
    let mut offset = 12;
    for (name, bytes) in lumps {
        wad.extend(length(offset).to_le_bytes());
        wad.extend(length(bytes.len()).to_le_bytes());
        let mut padded = [0u8; 8];
        for (to, from) in padded.iter_mut().zip(name.bytes()) {
            *to = from;
        }
        wad.extend(padded);
        offset += bytes.len();
    }
    wad
}
