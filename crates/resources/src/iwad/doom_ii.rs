use super::{Adapter, IwadProfile, MapNamingScheme};
use redlink_definitions::COMMERCIAL_TITLE_PAGES;
use redlink_definitions::GameMission;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "doom-ii",
        map_naming_scheme: MapNamingScheme::Numbered,
        map_title_prefix: "HUSTR_",
        display_name: "Doom II: Hell on Earth",
        episode_title_pictures: &[],
        missing_weapons: &[],
        missing_things: &[],
        title_pages: COMMERCIAL_TITLE_PAGES,
        mission: GameMission::DoomII,
        shareware: false,
    },
    file_name: Some("doom2.wad"),
    checksums: &[
        "30e3c2d0350b67bfbf47271970b74b2f",
        "d9153ced9fd5b898b36cc5844e35b520",
        "ea74a47a791fdef2e9f2ea8b8a9da13b",
        "d7a07e5d3f4625074312bc299d7ed33f",
        "c236745bb01d89bbb866c8fed81b6f8c",
        "25e1459ca71d321525f84628f45ca8cd",
        "a793ebcdd790afad4a1f39cc39a893bd",
        "43c2df32dc6c740cb11f34dc5ab693fa",
        "c3bea40570c23e511a7ed3ebcd9865f7",
    ],
    required_maps: &["MAP01", "MAP15", "MAP30"],
    excluded_maps: &["E1M1"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM", "REDTNT2", "CAMO1"],
};
