use super::{Adapter, IwadProfile, MapNamingScheme};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-2",
        map_naming_scheme: MapNamingScheme::Numbered,
        display_name: "Freedoom: Phase 2",
        episode_title_pictures: &[],
        missing_weapons: &[],
    },
    required_maps: &["MAP01"],
    excluded_maps: &["E1M1"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
