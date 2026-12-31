use redlink_resources::{LumpName, ResourceStore};

use super::StatusBars;
use crate::screen::ScreenPictures;

fn status_bars(bars: &str) -> Option<StatusBars> {
    let lump = format!(
        r#"{{"type": "statusbar", "version": "1.0.0",
        "data": {{"statusbars": [{bars}]}}}}"#
    );
    let mut wad = b"PWAD\x01\0\0\0".to_vec();
    wad.extend((12 + lump.len() as u32).to_le_bytes());
    wad.extend(lump.as_bytes());
    wad.extend(12_u32.to_le_bytes());
    wad.extend((lump.len() as u32).to_le_bytes());
    wad.extend(b"SBARDEF\0");
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("bars.wad", wad).unwrap();
    let map = LumpName::parse("MAP01").unwrap();
    StatusBars::new(&resources, &ScreenPictures::default(), map)
}

#[test]
fn each_view_size_from_10_on_has_a_bar_of_its_own() {
    let bars = r#"{"height": 40},
        {"height": 200, "fullscreenrender": true},
        {"height": 200}"#;
    let bars = status_bars(bars).unwrap();
    let heights = [2, 10, 11, 12, 13].map(|size| bars.height(size));
    assert_eq!(heights, [Some(40), Some(40), Some(0), Some(200), None]);
    assert!(status_bars("").is_none());
}
