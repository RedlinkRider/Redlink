use crate::{
    DebugMenu, DebugMenuAction, DebugMenuInput, MainMenu, MainMenuContents,
    MenuPage, ScreenFont, ScreenPicture, ScreenPictures, SkullCursor,
};

fn font() -> ScreenFont {
    ScreenFont::from_glyphs([(
        'A',
        ScreenPicture { image: 0, width: 4, height: 8, offset: [0, 0] },
    )])
}

#[test]
fn clicks_find_one_item_per_column_in_order() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 427.0);
    let mut row_one = Vec::new();
    for x in 0..427 {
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
            DebugMenuAction::ToggleAlwaysRun,
            DebugMenuAction::ToggleGhostMonsters,
        ]
    );
    assert_eq!(menu.click([0.0, 90.0]), None);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::ToggleGhostMonsters)
    );
}

#[test]
fn arrows_move_within_and_across_the_columns() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 320.0);
    let mut press = |input| {
        assert_eq!(menu.input(input), None);
        menu.input(DebugMenuInput::Activate)
    };
    assert_eq!(
        press(DebugMenuInput::Next),
        Some(DebugMenuAction::ToggleNoclip)
    );
    assert_eq!(press(DebugMenuInput::Next), Some(DebugMenuAction::ToggleFps));
    assert_eq!(press(DebugMenuInput::Next), Some(DebugMenuAction::Quit));
    assert_eq!(press(DebugMenuInput::Next), Some(DebugMenuAction::Resume));
    assert_eq!(
        press(DebugMenuInput::Right),
        Some(DebugMenuAction::ToggleAlwaysRun)
    );
    assert_eq!(
        press(DebugMenuInput::Previous),
        Some(DebugMenuAction::ToggleScreenMelt)
    );
    assert_eq!(
        press(DebugMenuInput::Right),
        Some(DebugMenuAction::TogglePlanePassing)
    );
    assert_eq!(press(DebugMenuInput::Right), Some(DebugMenuAction::Quit));
    assert_eq!(
        press(DebugMenuInput::Left),
        Some(DebugMenuAction::TogglePlanePassing)
    );
}

#[test]
fn columns_that_do_not_fit_wrap_below_without_covering_each_other() {
    for width in [200.0, 320.0] {
        let menu = DebugMenu::new(font(), &ScreenPictures::default(), width);
        let bars = menu.bar_rects();
        let tops: Vec<f32> = bars.iter().map(|bar| bar[1]).collect();
        let wrapped = tops.iter().any(|&top| top > tops[0] + 4.0 * 14.0);
        assert!(wrapped || width >= 320.0);
        for (index, a) in bars.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[2] <= width && a[3] <= 200.0, "{a:?}");
            for b in &bars[index + 1..] {
                let apart = a[2] <= b[0]
                    || b[2] <= a[0]
                    || a[3] <= b[1]
                    || b[3] <= a[1];
                assert!(apart, "{a:?} covers {b:?}");
            }
        }
    }
}

#[test]
fn value_labels_update_without_moving_the_selection() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default(), 320.0);
    menu.show_ghost_monsters(false);
    menu.show_always_run(true);
    menu.show_screen_melt(false);
    menu.show_field_of_view(100.0);
    menu.show_hud_size(12);
    menu.show_whole_line_slides(false);
    menu.show_corpse_slides(false);
    menu.show_plane_passing(true);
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
fn screen_pictures_preserve_the_border_flat_picture_size() {
    let flat =
        ScreenPicture { image: 17, width: 64, height: 64, offset: [0, 0] };
    let pictures = ScreenPictures::new(
        vec![(redlink_resources::LumpName::parse("GRNROCK").unwrap(), flat)],
        Some(flat.image),
    );

    assert_eq!(pictures.border_picture(), Some(flat));
}

#[test]
fn columns_sit_as_far_from_both_sides_with_labels_in_the_stripes_middle() {
    let stripe =
        ScreenPicture { image: 9, width: 8, height: 14, offset: [0, 0] };
    let pictures = ScreenPictures::new(
        ["M_LSLEFT", "M_LSCNTR", "M_LSRGHT"]
            .into_iter()
            .map(|name| {
                (redlink_resources::LumpName::parse(name).unwrap(), stripe)
            })
            .collect(),
        None,
    );
    for width in [320.0, 427.0, 569.0] {
        let menu = DebugMenu::new(font(), &pictures, width);
        let bars = menu.bars();
        let left = bars.iter().map(|bar| bar.0).fold(f32::MAX, f32::min);
        let right = bars.iter().map(|bar| bar.0 + bar.1).fold(0.0, f32::max);
        assert_eq!(left, width - right, "{width}");
        assert!(left >= 8.0, "{width}: no room for the cursor");
        let mut sprites = Vec::new();
        let mut menu = menu;
        menu.append_sprites(&mut sprites);
        let tops: Vec<f32> = sprites
            .iter()
            .filter(|sprite| sprite.image == 9)
            .map(|sprite| sprite.position[1])
            .collect();
        let stripe_top = tops.iter().copied().fold(f32::MAX, f32::min);
        let label_top = sprites
            .iter()
            .filter(|sprite| sprite.image == 0)
            .map(|sprite| sprite.position[1])
            .filter(|&y| y >= stripe_top)
            .fold(f32::MAX, f32::min);
        assert_eq!(label_top - stripe_top, (14.0 - 8.0) * 0.5);
    }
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
        Some(DebugMenuAction::ToggleAlwaysRun)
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

#[test]
fn wide_art_fills_a_wide_screen_and_shrinks_whole_on_a_narrow_one() {
    let placed = |width, viewport_width| {
        let picture =
            ScreenPicture { image: 0, width, height: 200, offset: [0, 0] };
        let sprite = picture.full_screen_sprite(viewport_width);
        (sprite.position, sprite.scale)
    };
    assert_eq!(placed(320, 426.0), ([0.0, 0.0], [1.0, 1.0]));
    assert_eq!(placed(426, 426.0), ([-53.0, 0.0], [1.0, 1.0]));
    assert_eq!(placed(640, 320.0), ([0.0, 50.0], [0.5, 0.5]));
}

#[test]
fn a_picture_is_moved_by_its_scaled_draw_offsets() {
    let picture =
        ScreenPicture { image: 3, width: 8, height: 8, offset: [4, -6] };
    let sprite = picture.sprite_at([100.0, 50.0], 0.5);
    assert_eq!(sprite.position, [98.0, 53.0]);
    assert_eq!((sprite.image, sprite.scale), (3, [0.5, 0.5]));
}

#[test]
fn wrapping_keeps_lines_inside_the_width_and_empty_lines() {
    let font = ScreenPictures::default().font();
    let lines = font.wrap("A LONG WARNING\n\nPRESS Y OR N.", 32.0);
    assert_eq!(lines, ["A LONG", "WARNING", "", "PRESS Y", "OR N."]);
    assert!(lines.iter().all(|line| font.measure_width(line) <= 32.0));
}

#[test]
fn a_message_made_while_playing_is_centred_line_by_line() {
    let contents = MainMenuContents {
        items: Vec::new(),
        top: 0.0,
        episodes: &[],
        help_pages: &[],
        nightmare_message: "",
        end_game_message: "",
        unavailable_message: "",
        quit_messages: &[],
    };
    let pictures = ScreenPictures::default();
    let menu = MainMenu::new(&pictures, font(), &contents);
    let text = menu.message_text("AAA\n\nA");
    let page = MenuPage::Text(&text);
    assert_eq!(menu.row_at(page, [160.0, 100.0]), None);

    let mut sprites = Vec::new();
    let skull = SkullCursor::new(&pictures);
    menu.append_sprites(page, &skull, 320.0, &mut sprites);
    let drawn: Vec<_> = sprites.iter().map(|sprite| sprite.position).collect();
    let height = f32::from(font().line_height());
    let top = 100.0 - 1.5 * height;
    let last = top + 2.0 * height;
    assert_eq!(
        drawn,
        [[154.0, top], [158.0, top], [162.0, top], [158.0, last]]
    );
}

#[test]
fn text_that_does_not_fit_wraps_and_shrinks_to_half_at_most() {
    // Every letter and space is 4 units wide.
    let font = ScreenPictures::default().font();
    let fit = |text: &str, height| font.fit(text, [80.0, height], 10.0);
    // What fits stays as it is, spaces and all.
    let kept = fit("AN  OLD   PIT\nBY ME", 20.0);
    assert_eq!(
        (kept.lines, kept.size),
        (vec!["AN  OLD   PIT".to_owned(), "BY ME".to_owned()], 1.0)
    );
    // There is room for a second line, so it wraps at full size.
    let name = "A NAME OF THIRTY-SIX LETTERS IN FULL";
    let wrapped = fit(name, 20.0);
    assert_eq!(wrapped.lines, ["A NAME OF THIRTY-SIX", "LETTERS IN FULL"]);
    assert_eq!(wrapped.size, 1.0);
    // In the height of one line it fits at half size.
    let small = fit(name, 10.0);
    assert_eq!((small.lines, small.size), (vec![name.to_owned()], 0.5));
    // It gets no smaller than that.
    let cut = fit(&[name; 4].join(" "), 10.0);
    assert_eq!((cut.lines.len(), cut.size), (2, 0.5));
    let last = cut.lines.last().map(String::as_str).unwrap_or_default();
    assert!(last.ends_with("..."), "{last}");
    assert!(font.measure_width(last) * cut.size <= 80.0);
}

#[test]
fn a_long_story_shrinks_and_then_breaks_its_lines_and_scrolls() {
    // Every letter and space is 4 units wide.
    let font = ScreenPictures::default().font();
    let fit = |text: &str| font.fit_lines(text, [80.0, 40.0], 10.0);
    let kept = fit("A LINE OF 20 LETTERS\n\nIN  FULL");
    assert_eq!(kept.lines, ["A LINE OF 20 LETTERS", "", "IN  FULL"]);
    assert_eq!(kept.size, 1.0);
    // Too wide, then too tall.
    assert_eq!(fit("A LINE OF NOT 20 BUT 32 LETTERS.").size, 0.625);
    assert_eq!(fit("1\n2\n3\n4\n5").size, 0.75);

    let long = "THIS LINE HAS MORE THAN THE 40 LETTERS THAT FIT\nEND";
    let story = fit(long);
    assert_eq!(
        story.lines,
        ["THIS LINE HAS MORE THAN THE 40 LETTERS", "THAT FIT", "END"]
    );
    assert_eq!(story.size, 0.5);
    let typed = |count| story.typed(&long[..count]).lines;
    assert_eq!(typed(0), [""; 0]);
    assert_eq!(typed(8), ["THIS LIN"]);
    assert_eq!(typed(40)[1..], ["T"]);
    assert_eq!(typed(long.len()), story.lines);
    let end = story.scrolled(10.0, 10.0);
    assert_eq!(end.lines, ["THAT FIT", "END"]);
}
