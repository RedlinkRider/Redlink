//! Identity metadata for known base game archives.

use crustywad::{Wad, map::MapGroup};

mod doom_shareware;
mod freedoom_1;
mod freedoom_2;
mod ultimate_doom;

struct Adapter {
    profile: IwadProfile,
    required_maps: &'static [&'static str],
    excluded_maps: &'static [&'static str],
    required_lumps: &'static [&'static str],
    excluded_lumps: &'static [&'static str],
}

/// A known IWAD identity, independent of gameplay compatibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IwadProfile {
    /// Stable identifier used in diagnostics.
    pub id: &'static str,
    /// Human-readable name for this edition.
    pub display_name: &'static str,
    /// Episode title pictures this edition's menu is expected to provide.
    /// Other optional menu pictures are resolved from the mounted resources.
    pub episode_title_pictures: &'static [&'static str],
    /// Flat tiled outside reduced viewports and wider status bars.
    pub view_border_flat: &'static str,
}

pub(crate) fn identify(
    wad: &Wad,
    maps: &[MapGroup],
) -> Result<Option<IwadProfile>, ()> {
    let mut matches = [
        doom_shareware::ADAPTER,
        ultimate_doom::ADAPTER,
        freedoom_1::ADAPTER,
        freedoom_2::ADAPTER,
    ]
    .into_iter()
    .filter_map(|adapter| {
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
