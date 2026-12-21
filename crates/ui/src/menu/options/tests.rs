use super::*;

const MAX_SCROLL: usize = 28;
const TRACK: ScreenPicture =
    ScreenPicture { image: 0, width: 8, height: 128, offset: [3, 123] };
const THUMB: ScreenPicture =
    ScreenPicture { image: 1, width: 5, height: 11, offset: [-1, 2] };

fn page(font: ScreenFont) -> OptionsPage {
    let mut page = OptionsPage::new(&ScreenPictures::default(), font);
    page.scrollbar_track = Some(TRACK);
    page.scrollbar_thumb = Some(THUMB);
    page
}

fn contents(scroll: usize, max_scroll: usize) -> OptionsContents<'static> {
    let row = |label| OptionsRow { label, value: "ON".into(), heading: false };
    OptionsContents {
        title: "Fixture",
        title_picture: false,
        layout: OptionsLayout::Narrow,
        rows: vec![row("First"), row("Second")],
        selected: 0,
        scroll,
        max_scroll,
        description: "",
    }
}

#[test]
fn scrollbar_is_hidden_when_all_rows_fit() {
    let mut page = page(ScreenPictures::default().font());
    let mut sprites = Vec::new();
    page.append_sprites(&contents(0, 0), 320.0, &mut sprites);
    assert!(sprites.is_empty());
    assert_eq!(page.scroll_at([319.0, 100.0], 0, 320.0), None);
}

#[test]
fn scrollbar_stays_inside_the_window_at_every_scroll_position() {
    let mut page = page(ScreenPictures::default().font());
    for viewport_width in [320.0, 426.0, 220.0] {
        let right = scrollbar_right(viewport_width);
        let left = right - f32::from(THUMB.width);
        let x = right - 1.0;
        let at = |point| page.scroll_at(point, MAX_SCROLL, viewport_width);
        assert_eq!(at([right, 199.0]), None);
        assert_eq!(at([left - 1.0, 199.0]), None);
        assert_eq!(at([x, 199.0]), Some(MAX_SCROLL));
        assert_eq!(at([x, 1.0]), Some(0));

        let mut previous_y = 0.0;
        for scroll in 0..=MAX_SCROLL {
            let mut sprites = Vec::new();
            page.append_sprites(
                &contents(scroll, MAX_SCROLL),
                viewport_width,
                &mut sprites,
            );
            let (thumb, track) = sprites.split_last().unwrap();
            assert_eq!(
                track.len(),
                usize::from(SCREEN_HEIGHT.div_ceil(TRACK.height))
            );
            for (tile, sprite) in track.iter().enumerate() {
                assert_eq!(sprite.image, TRACK.image);
                assert_eq!(
                    sprite.position,
                    [left, tile as f32 * f32::from(TRACK.height)]
                );
                assert_eq!(sprite.scale, [1.0, 1.0]);
            }
            assert_eq!(thumb.image, THUMB.image);
            assert_eq!(thumb.scale, [1.0, 1.0]);
            assert_eq!(thumb.position[0], left);
            let y = thumb.position[1];
            let bottom = f32::from(SCREEN_HEIGHT - THUMB.height);
            assert!((previous_y..=bottom).contains(&y));
            if scroll == 0 {
                assert_eq!(y, 0.0);
            }
            if scroll == MAX_SCROLL {
                assert_eq!(y, bottom);
            }
            previous_y = y;
        }
    }
}

#[test]
fn selected_text_uses_gold_translation_and_rows_are_a_glyph_pixel_apart() {
    let font = ScreenFont::from_glyphs((b'!'..=b'~').map(|code| {
        (
            char::from(code),
            ScreenPicture {
                image: u32::from(code),
                width: 5,
                height: 7,
                offset: [0; 2],
            },
        )
    }));
    let mut page = page(font);
    let mut sprites = Vec::new();
    page.append_sprites(&contents(0, 0), 320.0, &mut sprites);
    let at = |row| {
        sprites.iter().filter(move |sprite| {
            (sprite.position[1] - row_y(row)).abs() < 0.001
        })
    };
    assert!(at(0).any(|sprite| sprite.image == u32::from(b'>')));
    assert!(at(0).any(|sprite| sprite.position[0] > VALUE_RIGHT - 20.0));
    assert!(at(0).all(|sprite| sprite.shade == SELECTED_SHADE));
    assert!(at(1).all(|sprite| sprite.shade == ScreenShade::Plain));
    let glyph = at(0).next().unwrap();
    let gap = ROW_STEP - 7.0 * glyph.scale[1];
    assert!((gap - glyph.scale[1]).abs() < 0.001);
}
