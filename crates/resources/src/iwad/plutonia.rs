use super::{Adapter, IwadProfile, MapNamingScheme};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "plutonia",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "PHUSTR_",
        display_name: "Final Doom: The Plutonia Experiment",
        episode_title_pictures: &[],
        missing_weapons: &[],
    },
    file_name: Some("plutonia.wad"),
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP", "CAMO1"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
