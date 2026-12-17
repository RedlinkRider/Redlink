//! Identity metadata for known base game archives.

use crustywad::{Wad, map::MapGroup};
use md5::{Digest, Md5};
pub use redlink_definitions::{IwadProfile, MapNamingScheme};

mod doom_ii;
mod doom_shareware;
mod freedoom_1;
mod freedoom_2;
mod plutonia;
mod tnt;
mod ultimate_doom;

/// Things that are absent from the Doom games. Source: `P_LoadThings` and
/// `P_TouchSpecialThing`.
const DOOM_MISSING_THINGS: &[u16] =
    &[64, 65, 66, 67, 68, 69, 71, 72, 83, 84, 88, 89];

struct Adapter {
    profile: IwadProfile,
    /// The file name the original executable looks for, matched
    /// case-insensitively. Source: `D_IdentifyVersion`.
    file_name: Option<&'static str>,
    /// MD5 checksums of the known releases, cross-checked against Helion's
    /// table.
    checksums: &'static [&'static str],
    required_maps: &'static [&'static str],
    excluded_maps: &'static [&'static str],
    required_lumps: &'static [&'static str],
    excluded_lumps: &'static [&'static str],
}

const ADAPTERS: [Adapter; 7] = [
    doom_shareware::ADAPTER,
    doom_ii::ADAPTER,
    ultimate_doom::ADAPTER,
    freedoom_1::ADAPTER,
    freedoom_2::ADAPTER,
    tnt::ADAPTER,
    plutonia::ADAPTER,
];

/// How an IWAD was recognized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IdentifiedBy {
    Checksum,
    FileName,
    Contents,
}

/// The MD5 checksum of a whole IWAD, as lowercase hexadecimal.
pub(crate) fn checksum(bytes: &[u8]) -> String {
    Md5::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Identifies an IWAD by its checksum, then by the file name the original
/// looks for, then by the maps and lumps it contains. Each step needs
/// exactly one matching adapter; a step with none falls through to the next.
pub(crate) fn identify(
    checksum: Option<&str>,
    file_name: &str,
    wad: &Wad,
    maps: &[MapGroup],
) -> Result<Option<(IwadProfile, IdentifiedBy)>, ()> {
    let evidence = Evidence { checksum, file_name, wad, maps };
    for method in
        [IdentifiedBy::Checksum, IdentifiedBy::FileName, IdentifiedBy::Contents]
    {
        let mut found =
            ADAPTERS.iter().filter(|adapter| evidence.matches(adapter, method));
        if let Some(adapter) = found.next() {
            return if found.next().is_some() {
                Err(())
            } else {
                Ok(Some((adapter.profile, method)))
            };
        }
    }
    Ok(None)
}

struct Evidence<'a> {
    checksum: Option<&'a str>,
    file_name: &'a str,
    wad: &'a Wad,
    maps: &'a [MapGroup],
}

impl Evidence<'_> {
    fn matches(&self, adapter: &Adapter, method: IdentifiedBy) -> bool {
        match method {
            IdentifiedBy::Checksum => self
                .checksum
                .is_some_and(|sum| adapter.checksums.contains(&sum)),
            IdentifiedBy::FileName => adapter
                .file_name
                .is_some_and(|name| name.eq_ignore_ascii_case(self.file_name)),
            IdentifiedBy::Contents => {
                contents_match(adapter, self.wad, self.maps)
            }
        }
    }
}

fn contents_match(adapter: &Adapter, wad: &Wad, maps: &[MapGroup]) -> bool {
    let has_map = |name: &str| {
        maps.iter()
            .filter_map(|map| wad.lump(map.marker_index))
            .any(|lump| lump.name().eq_ignore_ascii_case(name))
    };
    let has_lump = |name: &str| {
        wad.lumps().iter().any(|lump| lump.name().eq_ignore_ascii_case(name))
    };
    adapter.required_maps.iter().copied().all(has_map)
        && !adapter.excluded_maps.iter().copied().any(has_map)
        && adapter.required_lumps.iter().copied().all(has_lump)
        && !adapter.excluded_lumps.iter().copied().any(has_lump)
}

#[cfg(test)]
mod tests {
    use super::{IdentifiedBy, checksum, identify};
    use crustywad::Wad;

    fn empty_iwad() -> Wad {
        let mut bytes = b"IWAD".to_vec();
        bytes.extend_from_slice(&0_i32.to_le_bytes());
        bytes.extend_from_slice(&12_i32.to_le_bytes());
        Wad::from_bytes(bytes).unwrap()
    }

    #[test]
    fn checksums_are_lowercase_md5() {
        assert_eq!(checksum(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn a_known_checksum_outranks_the_file_name() {
        let wad = empty_iwad();
        let tnt = "4e158d9953c79ccf97bd0663244cc6b6";
        let (profile, method) =
            identify(Some(tnt), "doom2.wad", &wad, &[]).unwrap().unwrap();
        assert_eq!((profile.id, method), ("tnt", IdentifiedBy::Checksum));
        let (profile, method) =
            identify(Some("0"), "DOOM2.WAD", &wad, &[]).unwrap().unwrap();
        assert_eq!((profile.id, method), ("doom-ii", IdentifiedBy::FileName));
        assert_eq!(identify(None, "doom.wad", &wad, &[]), Ok(None));
    }

    #[test]
    fn only_the_shareware_edition_refuses_pwads() {
        let shareware: Vec<_> = super::ADAPTERS
            .iter()
            .filter(|adapter| adapter.profile.shareware)
            .map(|adapter| adapter.profile.id)
            .collect();
        assert_eq!(shareware, ["doom-shareware"]);
    }

    #[test]
    fn only_dooms_games_lack_the_mega_sphere() {
        for adapter in &super::ADAPTERS {
            let profile = adapter.profile;
            assert_eq!(
                profile.missing_things.contains(&83),
                profile.mission == redlink_definitions::GameMission::Doom,
                "{}",
                profile.id
            );
        }
    }

    #[test]
    fn freedoom_phase_one_includes_the_fourth_episode_title_picture() {
        assert_eq!(
            super::freedoom_1::ADAPTER.profile.episode_title_pictures,
            ["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
        );
    }
}
