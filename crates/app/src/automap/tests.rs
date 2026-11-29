use super::*;

#[test]
fn styles_use_the_classic_palette_indices() {
    let expected = [
        (AutomapLineStyle::Wall, 176),
        (AutomapLineStyle::Secret, 176),
        (AutomapLineStyle::Teleporter, 184),
        (AutomapLineStyle::FloorStep, 64),
        (AutomapLineStyle::CeilingStep, 231),
        (AutomapLineStyle::Unchanged, 96),
        (AutomapLineStyle::Unmapped, 99),
        (AutomapLineStyle::Player, 209),
    ];
    for (style, index) in expected {
        assert_eq!(palette_index(style), index, "{style:?}");
    }
    assert_eq!((BACKGROUND_INDEX, GRID_INDEX), (0, 104));
}

#[test]
fn opposing_keys_cancel_and_single_keys_drive_full_rate() {
    let keys = PanKeys {
        left: true,
        right: true,
        up: true,
        zoom_out: true,
        ..PanKeys::default()
    };
    assert_eq!(
        keys.input(),
        AutomapViewInput { pan_x: 0.0, pan_y: 1.0, zoom: -1.0 }
    );
    assert_eq!(PanKeys::default().input(), AutomapViewInput::default());
}
