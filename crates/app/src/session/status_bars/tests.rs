use redlink_resources::{LumpName, ResourceStore, StatusBarWidget};

use super::{StatusBars, largest_view_size};
use crate::screen::ScreenPictures;

fn resources(bars: &str) -> ResourceStore {
    let lump = format!(
        r#"{{"type": "statusbar", "version": "1.0.0",
        "data": {{"hudfonts": [{{"name": "Small", "type": 0,
        "stem": "DIG"}}], "statusbars": [{bars}]}}}}"#
    );
    let mut wad = b"PWAD\x01\0\0\0".to_vec();
    wad.extend((12 + lump.len() as u32).to_le_bytes());
    wad.extend(lump.as_bytes());
    wad.extend(12_u32.to_le_bytes());
    wad.extend((lump.len() as u32).to_le_bytes());
    wad.extend(b"SBARDEF\0");
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("bars.wad", wad).unwrap();
    resources
}

fn status_bars(bars: &str) -> Option<StatusBars> {
    let resources = resources(bars);
    let map = LumpName::parse("MAP01").unwrap();
    StatusBars::new(&resources, &ScreenPictures::default(), map, |_| None)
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

#[test]
fn the_fourth_bar_adds_a_view_size() {
    let largest = |count| {
        largest_view_size(&resources(
            &vec![r#"{"height": 32}"#; count].join(","),
        ))
    };
    assert_eq!([0, 1, 3, 4, 27].map(largest), [12, 12, 12, 13, 36]);
}

#[test]
fn each_bar_knows_its_widgets() {
    let bars = r#"{"height": 32},
        {"height": 200, "children": [{"canvas": {"children": [
            {"component": {"type": "time", "font": "Small"}},
            {"component": {"type": "message", "font": "Small"}},
            {"component": {"type": "time", "font": "Small"}}
        ]}}]}"#;
    let bars = status_bars(bars).unwrap();
    assert!(bars.widgets(10).is_empty());
    let both = [StatusBarWidget::Time, StatusBarWidget::Message];
    assert_eq!(bars.widgets(11), both);
    assert!(bars.widgets(12).is_empty());
}
