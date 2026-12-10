use super::{Adapter, IwadProfile, MapNamingScheme};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "tnt",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "THUSTR_",
        display_name: "Final Doom: TNT - Evilution",
        episode_title_pictures: &[],
        missing_weapons: &[],
    },
    file_name: Some("tnt.wad"),
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP", "REDTNT2"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
