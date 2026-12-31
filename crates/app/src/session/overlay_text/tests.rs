use redlink_render::ScreenSprite;

use super::*;
use crate::screen::ScreenPicture;

const GLYPH: f32 = 8.0;

const NOTHING: ShownText = ShownText {
    fps: false,
    map_title: false,
    map_stats: false,
    speed: false,
    last_commands: false,
};
const EVERYTHING: ShownText = ShownText {
    fps: true,
    map_title: true,
    map_stats: true,
    speed: true,
    last_commands: true,
};

fn font() -> ScreenFont {
    ScreenFont::from_glyphs((b'!'..=b'~').map(|code| {
        let picture = ScreenPicture {
            image: u32::from(code),
            width: 8,
            height: 8,
            offset: [0; 2],
        };
        (char::from(code), picture)
    }))
}

fn sprites(
    shown: ShownText,
    map_open: bool,
    noclip: bool,
    width: f32,
    hud_top: f32,
) -> Vec<ScreenSprite> {
    let mut text = ScreenUi::new(font());
    let mut overlay = OverlayText::new(&mut text, &font());
    overlay.show(shown, false);
    overlay.set_title(&mut text, "E1M1");
    overlay.set_fps(&mut text, 60);
    overlay.set_stats(&mut text, 35 * 83, [(3, 20), (1, 5), (0, 2)]);
    overlay.place(&mut text, map_open, noclip, [width, 0.0], hud_top, 0.0);
    let mut output = Vec::new();
    text.append_sprites(&mut output);
    output
}

/// The right-aligned lines from the top down, without their spaces.
fn corner_lines(sprites: &[ScreenSprite], width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    loop {
        let y = lines.len() as f32 * GLYPH;
        let row: Vec<_> =
            sprites.iter().filter(|sprite| sprite.position[1] == y).collect();
        let Some(last) = row.last() else { return lines };
        assert_eq!(last.position[0] + GLYPH, width);
        lines.push(
            row.iter().map(|sprite| char::from(sprite.image as u8)).collect(),
        );
    }
}

#[test]
fn the_corner_lines_that_show_stack_without_gaps() {
    let stats = ["00:01:23", "MONSTERS:3/20", "ITEMS:1/5", "SECRETS:0/2"];
    for width in [320.0, 427.0] {
        for (noclip, fps, map_stats) in [
            (true, true, true),
            (false, true, true),
            (true, false, true),
            (false, false, true),
            (true, true, false),
            (false, false, false),
        ] {
            let shown = ShownText { fps, map_stats, ..NOTHING };
            let mut expected = Vec::new();
            expected.extend(noclip.then_some("NOCLIP"));
            expected.extend(fps.then_some("FPS:60"));
            expected.extend(stats.into_iter().filter(|_| map_stats));
            let sprites = sprites(shown, true, noclip, width, 168.0);
            assert_eq!(corner_lines(&sprites, width), expected);
        }
    }
}

#[cfg(feature = "devtools")]
#[test]
fn renderer_info_stays_below_the_text_at_the_top_left() {
    for (fps, left_bottom, top) in
        [(true, 0.0, GLYPH), (false, 0.0, 0.0), (true, 50.0, 50.0)]
    {
        let mut text = ScreenUi::new(font());
        let mut overlay = OverlayText::new(&mut text, &font());
        overlay.show(ShownText { fps, ..NOTHING }, true);
        overlay.set_fps(&mut text, 60);
        overlay.set_renderer(&mut text, "VULKAN\n9 DRAWS");
        overlay.place(
            &mut text,
            false,
            false,
            [320.0, 0.0],
            168.0,
            left_bottom,
        );
        let mut sprites = Vec::new();
        text.append_sprites(&mut sprites);
        let info = &sprites[sprites.len() - "VULKAN9DRAWS".len()..];
        let (backend, draws) = info.split_at("VULKAN".len());
        assert!(backend.iter().all(|sprite| sprite.position[1] == top));
        assert!(draws.iter().all(|sprite| sprite.position[1] == top + GLYPH));
    }
}

#[test]
fn the_title_sits_just_above_the_hud() {
    for hud_top in [144.0, 168.0, 200.0] {
        let shown = ShownText { map_title: true, ..NOTHING };
        let sprites = sprites(shown, true, false, 320.0, hud_top);
        assert_eq!(sprites.len(), 4);
        assert!(
            sprites
                .iter()
                .all(|sprite| sprite.position[1] == hud_top - 1.0 - GLYPH)
        );
    }
}

#[test]
fn a_closed_map_leaves_only_noclip_and_the_frame_rate() {
    let sprites = sprites(EVERYTHING, false, true, 320.0, 168.0);
    assert_eq!(corner_lines(&sprites, 320.0), ["NOCLIP", "FPS:60"]);
    assert_eq!(sprites.len(), "NOCLIPFPS:60".len());
}

#[test]
fn the_clock_shows_hours_minutes_and_seconds() {
    for (tics, line) in
        [(34, "00:00:00"), (35 * 83, "00:01:23"), (35 * 3723, "01:02:03")]
    {
        assert_eq!(clock(tics), line);
    }
}

#[test]
fn text_that_a_status_bar_shows_leaves_no_gap() {
    use StatusBarWidget::{FpsCounter, LevelTitle, StatTotals, Time};

    for (replaced, expected) in [
        (vec![Time], "FPS:60 MONSTERS:3/20 ITEMS:1/5 SECRETS:0/2"),
        (vec![FpsCounter, StatTotals], "00:01:23"),
        (vec![FpsCounter, StatTotals, Time, LevelTitle], ""),
    ] {
        let mut text = ScreenUi::new(font());
        let mut overlay = OverlayText::new(&mut text, &font());
        overlay.show(EVERYTHING, false);
        overlay.set_title(&mut text, "E1M1");
        overlay.set_fps(&mut text, 60);
        overlay.set_stats(&mut text, 35 * 83, [(3, 20), (1, 5), (0, 2)]);
        overlay.replace_with(&replaced);
        overlay.place(&mut text, true, false, [320.0, 0.0], 168.0, 0.0);
        let mut sprites = Vec::new();
        text.append_sprites(&mut sprites);
        assert_eq!(corner_lines(&sprites, 320.0).join(" "), expected);
        let title = sprites.iter().any(|it| it.position[1] == 167.0 - GLYPH);
        assert_eq!(title, !replaced.contains(&LevelTitle));
    }
}
