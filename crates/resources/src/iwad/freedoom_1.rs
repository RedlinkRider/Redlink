use super::{Adapter, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-1",
        display_name: "Freedoom: Phase 1",
    },
    required_maps: &["E1M1", "E2M1", "E3M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
