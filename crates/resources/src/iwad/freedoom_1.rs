use super::{Adapter, DOOM_MISSING_THINGS, IwadProfile, MapNamingScheme};
use redlink_definitions::GameMission;
use redlink_definitions::RETAIL_TITLE_PAGES;
use redlink_definitions::actors::WeaponType;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-1",
        map_naming_scheme: MapNamingScheme::Episodes,
        map_title_prefix: "HUSTR_",
        display_name: "Freedoom: Phase 1",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
        missing_weapons: &[WeaponType::SuperShotgun],
        missing_things: DOOM_MISSING_THINGS,
        title_pages: RETAIL_TITLE_PAGES,
        mission: GameMission::Doom,
        shareware: false,
    },
    file_name: Some("freedoom1.wad"),
    checksums: &[],
    required_maps: &["E1M1", "E2M1", "E3M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
