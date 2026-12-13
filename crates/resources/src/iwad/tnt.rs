use super::{Adapter, IwadProfile, MapNamingScheme};
use redlink_definitions::COMMERCIAL_TITLE_PAGES;
use redlink_definitions::GameMission;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "tnt",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "THUSTR_",
        display_name: "Final Doom: TNT - Evilution",
        episode_title_pictures: &[],
        missing_weapons: &[],
        missing_things: &[],
        title_pages: COMMERCIAL_TITLE_PAGES,
        mission: GameMission::Tnt,
        shareware: false,
    },
    file_name: Some("tnt.wad"),
    checksums: &[
        "4e158d9953c79ccf97bd0663244cc6b6",
        "1d39e405bf6ee3df69a8d2646c8d5c49",
    ],
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP", "REDTNT2"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
