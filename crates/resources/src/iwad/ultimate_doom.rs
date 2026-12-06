use super::{Adapter, CampaignLayout, IwadProfile};

pub(super) const ADAPTER: Adapter = Adapter {
    profile: IwadProfile {
        id: "ultimate-doom",
        campaign_layout: CampaignLayout::Episodes,
        display_name: "The Ultimate Doom",
        episode_title_pictures: &["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"],
    },
    required_maps: &["E1M1", "E2M1", "E3M1", "E4M1"],
    excluded_maps: &["MAP01"],
    required_lumps: &["PLAYPAL", "COLORMAP"],
    excluded_lumps: &["FREEDOOM", "FREEDM"],
};
