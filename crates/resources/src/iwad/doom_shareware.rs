use super::{Adapter, CampaignLayout, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "doom-shareware",
        campaign_layout: CampaignLayout::Episodes,
        display_name: "Doom (shareware)",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3"],
    },
    required_maps: &[
        "E1M1", "E1M2", "E1M3", "E1M4", "E1M5", "E1M6", "E1M7", "E1M8", "E1M9",
    ],
    excluded_maps: &["E2M1", "E3M1", "E4M1", "MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
