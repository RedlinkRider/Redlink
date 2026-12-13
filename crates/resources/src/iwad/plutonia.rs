use super::{Adapter, IwadProfile, MapNamingScheme};
use redlink_definitions::COMMERCIAL_TITLE_PAGES;
use redlink_definitions::GameMission;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "plutonia",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "PHUSTR_",
        display_name: "Final Doom: The Plutonia Experiment",
        episode_title_pictures: &[],
        missing_weapons: &[],
        missing_things: &[],
        title_pages: COMMERCIAL_TITLE_PAGES,
        mission: GameMission::Plutonia,
        shareware: false,
    },
    file_name: Some("plutonia.wad"),
    checksums: &[
        "75c8cf89566741fa9d22447604053bd7",
        "3493be7e1e2588bc9c8b31eab2587a04",
    ],
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP", "CAMO1"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
