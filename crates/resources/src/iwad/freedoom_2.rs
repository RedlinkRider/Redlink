use super::{Adapter, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-2",
        display_name: "Freedoom: Phase 2",
        episode_title_pictures: &[],
        view_border_flat: "GRNROCK",
    },
    required_maps: &["MAP01"],
    excluded_maps: &["E1M1"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
