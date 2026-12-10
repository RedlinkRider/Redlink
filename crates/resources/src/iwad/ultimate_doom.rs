use super::{Adapter, IwadProfile, MapNamingScheme};
use redlink_definitions::actors::WeaponType;

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "ultimate-doom",
        map_naming_scheme: MapNamingScheme::Episodes,
        map_title_prefix: "HUSTR_",
        display_name: "The Ultimate Doom",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
        missing_weapons: &[WeaponType::SuperShotgun],
    },
    file_name: None,
    required_maps: &["E1M1", "E2M1", "E3M1", "E4M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
