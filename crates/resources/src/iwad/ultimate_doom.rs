use super::{Adapter, DOOM_MISSING_THINGS, IwadProfile, MapNamingScheme};
use redlink_definitions::GameMission;
use redlink_definitions::RETAIL_TITLE_PAGES;
use redlink_definitions::actors::WeaponType;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "ultimate-doom",
        map_naming_scheme: MapNamingScheme::Episodes,
        map_title_prefix: "HUSTR_",
        display_name: "The Ultimate Doom",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
        missing_weapons: &[WeaponType::SuperShotgun],
        missing_things: DOOM_MISSING_THINGS,
        title_pages: RETAIL_TITLE_PAGES,
        mission: GameMission::Doom,
        shareware: false,
    },
    file_name: None,
    checksums: &[
        "c4fe9fd920207691a9f493668e0a2083",
        "0c8758f102ccafe26a3040bee8ba5021",
        "72286ddc680d47b9138053dd944b2a3d",
        "fb35c4a5a9fd49ec29ab6e900572c524",
    ],
    required_maps: &["E1M1", "E2M1", "E3M1", "E4M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
