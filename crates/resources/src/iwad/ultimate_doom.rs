use super::{Adapter, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "ultimate-doom",
        display_name: "The Ultimate Doom",
    },
    required_maps: &["E1M1", "E2M1", "E3M1", "E4M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
