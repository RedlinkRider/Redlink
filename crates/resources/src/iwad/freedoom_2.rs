use super::{Adapter, IwadProfile, MapNamingScheme};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-2",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "HUSTR_",
        display_name: "Freedoom: Phase 2",
        episode_title_pictures: &[],
        missing_weapons: &[],
    },
    file_name: Some("freedoom2.wad"),
    checksums: &[],
    required_maps: &["MAP01"],
    excluded_maps: &["E1M1"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
