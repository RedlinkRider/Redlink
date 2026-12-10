//! Identity metadata for known base game archives.

use crustywad::{Wad, map::MapGroup};
pub use redlink_definitions::{IwadProfile, MapNamingScheme};

mod doom_ii;
mod doom_shareware;
mod freedoom_1;
mod freedoom_2;
mod plutonia;
mod tnt;
mod ultimate_doom;

struct Adapter {
    profile: IwadProfile,
    /// The file name the original executable looks for, matched first and
    /// case-insensitively. Source: `D_IdentifyVersion`.
    file_name: Option<&'static str>,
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

/// Identifies an IWAD by its file name as the original does, and failing
/// that by the maps and lumps it contains.
pub(crate) fn identify(
    file_name: &str,
    wad: &Wad,
    maps: &[MapGroup],
) -> Result<Option<IwadProfile>, ()> {
    if let Some(adapter) = ADAPTERS.iter().find(|adapter| {
        adapter
            .file_name
            .is_some_and(|name| name.eq_ignore_ascii_case(file_name))
    }) {
        return Ok(Some(adapter.profile));
    }
    let mut matches = ADAPTERS.iter().filter_map(|adapter| {
        let has_map = |name: &str| {
            maps.iter()
                .filter_map(|map| wad.lump(map.marker_index))
                .any(|lump| lump.name().eq_ignore_ascii_case(name))
        };
        let has_lump = |name: &str| {
            wad.lumps()
                .iter()
                .any(|lump| lump.name().eq_ignore_ascii_case(name))
        };
        (adapter.required_maps.iter().copied().all(has_map)
            && !adapter.excluded_maps.iter().copied().any(has_map)
            && adapter.required_lumps.iter().copied().all(has_lump)
            && !adapter.excluded_lumps.iter().copied().any(has_lump))
        .then_some(adapter.profile)
    });
    let profile = matches.next();
    if matches.next().is_some() { Err(()) } else { Ok(profile) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn freedoom_phase_one_includes_the_fourth_episode_title_picture() {
        assert_eq!(
            super::freedoom_1::ADAPTER.profile.episode_title_pictures,
            ["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
        );
    }
}
