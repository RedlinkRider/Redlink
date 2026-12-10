use super::{Adapter, IwadProfile, MapNamingScheme};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "doom-ii",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "HUSTR_",
        display_name: "Doom II: Hell on Earth",
        episode_title_pictures: &[],
        missing_weapons: &[],
    },
    file_name: Some("doom2.wad"),
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM", "REDTNT2", "CAMO1"],
};
