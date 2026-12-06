use super::{Adapter, CampaignLayout, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "freedoom-phase-2",
        campaign_layout: CampaignLayout::Numbered,
        display_name: "Freedoom: Phase 2",
        episode_title_pictures: &[],
    },
    required_maps: &["MAP01"],
    excluded_maps: &["E1M1"],
    required_lumps: &["FREEDOOM"],
    excluded_lumps: &["FREEDM"],
};
