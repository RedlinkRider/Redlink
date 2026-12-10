use crate::{
    DebugMenu, DebugMenuAction, DebugMenuInput, ScreenFont, ScreenPicture,
    ScreenPictures,
};

fn font() -> ScreenFont {
    ScreenFont::from_glyphs([(
        'A',
        ScreenPicture { image: 0, width: 4, height: 8, offset: [0, 0] },
    )])
}

#[test]
fn clicks_find_one_item_per_column_in_order() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 320.0);
    let mut row_one = Vec::new();
    for x in 0..320 {
        if let Some(action) = menu.click([x as f32, 90.0])
            && row_one.last() != Some(&action)
        {
            row_one.push(action);
        }
    }
    assert_eq!(
        row_one,
        [
            DebugMenuAction::Resume,
            DebugMenuAction::ToggleNoclip,
            DebugMenuAction::ToggleAlwaysRun,
        ]
    );
    assert_eq!(menu.click([0.0, 90.0]), None);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::ToggleAlwaysRun)
    );
}

#[test]
fn arrows_move_within_and_across_the_columns() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 320.0);
    let mut press = |input| {
        assert_eq!(menu.input(input), None);
        menu.input(DebugMenuInput::Activate)
    };
    assert_eq!(press(DebugMenuInput::Next), Some(DebugMenuAction::Quit));
    assert_eq!(press(DebugMenuInput::Next), Some(DebugMenuAction::Resume));
    assert_eq!(
        press(DebugMenuInput::Right),
        Some(DebugMenuAction::ToggleNoclip)
    );
    assert_eq!(
        press(DebugMenuInput::Previous),
        Some(DebugMenuAction::ToggleGhostMonsters)
    );
    assert_eq!(
        press(DebugMenuInput::Right),
        Some(DebugMenuAction::ChangeHudSize)
    );
    assert_eq!(press(DebugMenuInput::Right), Some(DebugMenuAction::Quit));
    assert_eq!(
        press(DebugMenuInput::Left),
        Some(DebugMenuAction::ToggleFieldOfView)
    );
}

#[test]
fn value_labels_update_without_moving_the_selection() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 320.0);
    menu.show_ghost_monsters(false);
    menu.show_always_run(true);
    menu.show_screen_melt(false);
    menu.show_field_of_view(100.0);
    menu.show_hud_size(12);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::Resume)
    );
}

#[test]
fn columns_are_equal_and_fit_a_four_by_three_screen() {
    let bars = DebugMenu::new(font(), &ScreenPictures::default(), 320.0).bars();
    let width = bars[0].1;
    assert!(bars.iter().all(|&(_, w)| w == width));
    let left = bars.iter().map(|bar| bar.0).fold(f32::MAX, f32::min);
    let right = bars.iter().map(|bar| bar.0 + bar.1).fold(0.0, f32::max);
    assert!(left >= 0.0 && right <= 320.0);
    let wide = DebugMenu::new(font(), &ScreenPictures::default(), 427.0).bars();
    assert!(wide[0].1 > width);
}

#[test]
fn resizing_relays_the_columns_and_keeps_the_selection() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 427.0);
    menu.show_field_of_view(100.0);
    assert_eq!(menu.input(DebugMenuInput::Right), None);
    menu.set_viewport_width(320.0);
    let bars = menu.bars();
    let right = bars.iter().map(|bar| bar.0 + bar.1).fold(0.0, f32::max);
    assert!(right <= 320.0);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::ToggleNoclip)
    );
}

#[test]
fn a_framed_ui_marks_its_pictures_and_text_framed() {
    let picture =
        ScreenPicture { image: 1, width: 320, height: 200, offset: [0, 0] };
    for framed in [false, true] {
        let mut builder = crate::ScreenUiBuilder::new(font());
        if framed {
            builder.framed();
        }
        builder.picture(picture, [-160.0, 0.0]);
        builder.text("A", [10.0, 10.0]);
        let mut sprites = Vec::new();
        builder.build().append_sprites(&mut sprites);
        assert_eq!(sprites.len(), 2);
        assert!(sprites.iter().all(|sprite| sprite.framed == framed));
    }
}

#[test]
fn a_mirrored_picture_fills_the_same_box_drawn_leftward() {
    let picture =
        ScreenPicture { image: 1, width: 30, height: 20, offset: [0, 0] };
    let mut builder = crate::ScreenUiBuilder::new(font());
    builder.mirrored_picture(picture, [100.0, 50.0]);
    let mut ui = builder.build();
    ui.set_scale([2.0, 2.0]);
    let mut sprites = Vec::new();
    ui.append_sprites(&mut sprites);
    let sprite = sprites.first().copied().unwrap_or_else(|| unreachable!());
    assert_eq!(sprite.position, [260.0, 100.0]);
    assert_eq!(sprite.scale, [-2.0, 2.0]);
}

#[test]
fn a_column_stacks_rows_apart_above_its_held_bottom() {
    use crate::{ScreenAnchor, ScreenColumn};

    let mut column = ScreenColumn::new(10.0, 200.0, 5.0);
    assert_eq!(column.hold_bottom(40.0), Some(160.0));
    assert_eq!(column.place(60.0), Some(10.0));
    assert!(column.fits(&[30.0, 45.0]));
    assert!(!column.fits(&[30.0, 46.0]));
    assert_eq!(column.place(30.0), Some(75.0));
    assert_eq!(column.place(46.0), None);
    assert_eq!(column.place(45.0), Some(110.0));
    assert_eq!(column.hold_bottom(1.0), None);

    assert_eq!(ScreenAnchor::Left(4.0).x(320.0, 20.0), 4.0);
    assert_eq!(ScreenAnchor::Center(-30.0).x(320.0, 20.0), 120.0);
    assert_eq!(ScreenAnchor::Right(4.0).x(320.0, 20.0), 296.0);
}
