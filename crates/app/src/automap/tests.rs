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
        (AutomapLineStyle::Thing, 112),
        (AutomapLineStyle::Crosshair, 96),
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

#[test]
fn surfaces_are_sampled_at_most_once_per_classic_tic() {
    let mut pacer = SamplePacer::new();
    assert!(pacer.due(0.0), "the first frame samples");
    let frame = 1.0 / 400.0;
    let sampled = (0..400).filter(|_| pacer.due(frame)).count();
    assert!((34..=35).contains(&sampled), "{sampled} samples in a second");
    assert!(pacer.due(1.0), "a long frame samples");
    assert!(!pacer.due(0.0), "but only once");
}
