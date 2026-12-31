use super::{GlyphSpacing, read};
use crate::tests::wad;
use crate::{LumpName, ResourceStore};

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

#[test]
fn fonts_and_bars_have_all_their_fields() {
    let (bars, problems) = read(
        br#"{"type": "statusbar", "version": "1.2.0", "data": {
        "numberfonts": [
            {"name": "A", "type": 0, "stem": "STT"},
            {"name": "B", "type": 1, "stem": "STG"},
            {"name": "C", "type": 2, "stem": "STYS"},
            {"name": "D", "type": 3, "stem": "STYS"},
            {"name": "E", "type": 0}],
        "statusbars": [
            {"name": "Low", "height": 40, "fillflat": "FLOOR7_2",
             "children": []},
            {"height": 200, "fullscreenrender": true, "fillflat": null,
             "children": null},
            {"height": 201}
        ]}}"#,
    )
    .unwrap();
    let fonts: Vec<_> = bars
        .number_fonts
        .iter()
        .map(|it| (it.name.as_str(), it.stem.as_str(), it.spacing))
        .collect();
    assert_eq!(
        fonts,
        [
            ("A", "STT", GlyphSpacing::Zero),
            ("B", "STG", GlyphSpacing::Widest),
            ("C", "STYS", GlyphSpacing::Own),
        ]
    );
    let bars: Vec<_> = bars
        .bars
        .iter()
        .map(|it| (it.name.as_deref(), it.height, it.fullscreen, it.flat))
        .collect();
    assert_eq!(
        bars,
        [
            (Some("Low"), 40, false, Some(name("FLOOR7_2"))),
            (None, 200, true, None),
        ]
    );
    assert_eq!(
        problems,
        [
            "line 6: a font is left out: `type` needs to be 0, 1 or 2",
            "line 7: a font is left out: `stem` needs a text",
            "line 13: a status bar is left out: `height` needs a number from \
             0 to 200",
        ]
    );
}

#[test]
fn the_last_lump_counts_if_it_has_a_bar() {
    let mut store = ResourceStore::new();
    let mut mount = |text: &str| {
        let bytes = wad(&[("SBARDEF", text.as_bytes())]);
        store.mount_wad_bytes("bar.wad", bytes).unwrap();
        store.status_bars().map(|it| it.bars[0].height)
    };
    let lump = |bars: &str| {
        format!(
            r#"{{"type": "statusbar", "version": "1.0.0",
            "data": {{"statusbars": [{bars}]}}}}"#
        )
    };
    assert_eq!(mount(&lump(r#"{"height": 32}, {"height": 200}"#)), Some(32));
    assert_eq!(mount(&lump(r#"{"height": 16}"#)), Some(16));
    assert_eq!(mount(&lump("")), None);
    assert_eq!(mount("no JSON"), None);
}
