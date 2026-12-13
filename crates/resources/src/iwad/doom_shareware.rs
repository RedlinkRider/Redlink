use super::{Adapter, DOOM_MISSING_THINGS, IwadProfile, MapNamingScheme};
use redlink_definitions::GameMission;
use redlink_definitions::REGISTERED_TITLE_PAGES;
use redlink_definitions::actors::WeaponType;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "doom-shareware",
        map_naming_scheme: MapNamingScheme::Episodes,
        map_title_prefix: "HUSTR_",
        display_name: "Doom (shareware)",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3"],
        missing_weapons: &[
            WeaponType::PlasmaRifle,
            WeaponType::Bfg9000,
            WeaponType::SuperShotgun,
        ],
        missing_things: DOOM_MISSING_THINGS,
        title_pages: REGISTERED_TITLE_PAGES,
        mission: GameMission::Doom,
        shareware: true,
    },
    file_name: Some("doom1.wad"),
    checksums: &[
        "90facab21eede7981be10790e3f82da2",
        "52cbc8882f445573ce421fa5453513c1",
        "30aa5beb9e5ebfbbe1e1765561c08f38",
        "a21ae40c388cb6f2c3cc1b95589ee693",
        "e280233d533dcc28c1acd6ccdc7742d4",
        "762fd6d4b960d4b759730f01387a50a1",
        "c428ea394dc52835f2580d5bfd50d76f",
        "5f4eb849b1af12887dec04a2a12e5e62",
        "f0cefca49926d00903cf57551d901abe",
    ],
    required_maps: &[
        "E1M1", "E1M2", "E1M3", "E1M4", "E1M5", "E1M6", "E1M7", "E1M8", "E1M9",
    ],
    excluded_maps: &["E2M1", "E3M1", "E4M1", "MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
