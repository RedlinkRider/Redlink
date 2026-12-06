use super::{Adapter, CampaignLayout, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-1",
        campaign_layout: CampaignLayout::Episodes,
        display_name: "Freedoom: Phase 1",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3"],
    },
    required_maps: &["E1M1", "E2M1", "E3M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
