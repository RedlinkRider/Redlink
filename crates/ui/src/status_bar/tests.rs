use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::{
    LumpName, ResourceStore, StatusBarWidget, StatusBars, Translucency,
};

use super::{
    StatusBarAmmo, StatusBarArt, StatusBarCarousel, StatusBarIcon,
    StatusBarMinimap, StatusBarPart, StatusBarScene, StatusBarTitles,
    StatusBarValues, StatusBarWeapon,
};
use crate::{Expression, Face, ScreenPicture, ScreenPictures};

mod values;

/// Pictures by name, size and offset. Each one's image is its place here.
const PICTURES: [(&str, [u16; 2], [i16; 2]); 21] = [
    ("STBAR", [320, 32], [0, 0]),
    ("STNUM0", [14, 16], [0, 0]),
    ("STNUM1", [11, 16], [-1, 0]),
    ("STNUM7", [15, 16], [0, 0]),
    ("STNUM9", [14, 16], [0, 0]),
    ("STMINUS", [8, 6], [0, -5]),
    ("STPRCNT", [13, 16], [0, 0]),
    ("STKEYS3", [7, 7], [0, 0]),
    ("BOX", [10, 20], [2, 5]),
    ("STFST21", [24, 29], [-5, -2]),
    ("STFB0", [35, 31], [0, 1]),
    ("STFDEAD0", [24, 29], [-5, -2]),
    ("TINY", [3, 3], [0, 0]),
    ("DIG048", [5, 6], [0, 0]),
    ("DIG049", [3, 6], [0, 0]),
    ("DIG065", [6, 7], [0, 0]),
    ("STCFN049", [4, 7], [0, 0]),
    ("STCFN065", [8, 7], [0, 0]),
    ("GREEN0", [5, 6], [0, 0]),
    ("HIGH", [40, 48], [-126, -106]),
    ("WIDE", [128, 40], [-96, -128]),
];

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// The place of a picture among [`PICTURES`].
fn image(name: &str) -> u32 {
    PICTURES.iter().position(|(it, ..)| *it == name).unwrap() as u32
}

fn pictures() -> ScreenPictures {
    let picture = |&(lump, size, offset): &(&str, [u16; 2], _)| {
        let [width, height] = size;
        let image = image(lump);
        (name(lump), ScreenPicture { image, width, height, offset })
    };
    let pictures: Vec<_> = PICTURES.iter().map(picture).collect();
    let (_, green) = pictures[image("GREEN0") as usize];
    ScreenPictures::new(pictures, None)
        .with_translated(vec![([name("DIG048"), name("CRGREEN")], green)])
}

/// The bars of a lump with number fonts of all three spacings.
fn bars(bar: &str, elements: &str) -> StatusBars {
    let lump = format!(
        r#"{{"type": "statusbar", "version": "1.2.0", "data": {{
        "numberfonts": [{{"name": "zero", "type": 0, "stem": "ST"}},
            {{"name": "widest", "type": 1, "stem": "ST"}},
            {{"name": "own", "type": 2, "stem": "ST"}}],
        "hudfonts": [{{"name": "zero", "type": 0, "stem": "DIG"}},
            {{"name": "own", "type": 2, "stem": "DIG"}},
            {{"name": "missing", "type": 2, "stem": "NO"}}],
        "statusbars": [{{{bar}, "children": [{elements}]}}]}}}}"#
    );
    let mut wad = b"PWAD\x01\0\0\0".to_vec();
    wad.extend((12 + lump.len() as u32).to_le_bytes());
    wad.extend(lump.as_bytes());
    wad.extend(12_u32.to_le_bytes());
    wad.extend((lump.len() as u32).to_le_bytes());
    wad.extend(b"SBARDEF\0");
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("bars.wad", wad).unwrap();
    store.status_bars().unwrap().clone()
}

const USUAL: Translucency = Translucency { front: 0.66, back: 0.34 };
const HALF: Translucency = Translucency { front: 0.5, back: 0.5 };

fn mixing(table: Option<LumpName>) -> Option<Translucency> {
    match table {
        None => Some(USUAL),
        Some(table) => (table.as_str() == "HALF").then_some(HALF),
    }
}

fn values() -> StatusBarValues {
    StatusBarValues {
        health: 100,
        armor: 77,
        full_armor: 100,
        weapons: vec![
            StatusBarWeapon { number: 0, owned: true, slot: 1, ammo: None },
            StatusBarWeapon { number: 1, owned: true, slot: 2, ammo: Some(0) },
            StatusBarWeapon { number: 2, owned: false, slot: 3, ammo: Some(1) },
        ],
        ready_weapon: 1,
        ammo: vec![
            StatusBarAmmo { number: 0, held: 50, most: 200 },
            StatusBarAmmo { number: 1, held: 0, most: 50 },
        ],
        level: 7,
        ..StatusBarValues::default()
    }
}

/// Two counts, of which one is complete.
fn widgets() -> Vec<(StatusBarWidget, Vec<StatusBarPart>)> {
    let part = |label: &str, value: &str, green_value| StatusBarPart {
        label: label.to_owned(),
        value: value.to_owned(),
        green_label: false,
        green_value,
    };
    let parts = vec![part("A", "1", false), part("A", "0", true)];
    vec![(StatusBarWidget::StatTotals, parts)]
}

/// Four weapons, of which the second is chosen and not yet in the middle. The
/// first has an icon, the last only a sprite.
fn carousel() -> StatusBarCarousel {
    let name = |name| LumpName::parse(name).ok();
    let none = StatusBarIcon::default();
    let boxed = StatusBarIcon { chosen: name("BOX"), ..none };
    let tiny = StatusBarIcon { usual: name("TINY"), ..none };
    let sprite = name("TINY");
    let last = StatusBarIcon { usual: name("MISSING"), sprite, ..none };
    let weapons = vec![tiny, boxed, none, last];
    StatusBarCarousel { weapons, chosen: 1, away: 0.25 }
}

fn paint(bar: &str, elements: &str, screen_width: f32) -> Vec<ScreenSprite> {
    paint_after(0, bar, elements, screen_width)
}

/// What a status bar shows after some tics on the map.
fn paint_after(
    level_tics: u32,
    bar: &str,
    elements: &str,
    screen_width: f32,
) -> Vec<ScreenSprite> {
    paint_weapons(&carousel(), level_tics, bar, elements, screen_width)
}

/// The same with these weapons passing by.
fn paint_weapons(
    carousel: &StatusBarCarousel,
    level_tics: u32,
    bar: &str,
    elements: &str,
    screen_width: f32,
) -> Vec<ScreenSprite> {
    let bars = bars(bar, elements);
    let pictures = pictures();
    let mut sprites = Vec::new();
    let scene = StatusBarScene {
        art: &StatusBarArt::new(&bars, &pictures, mixing),
        pictures: &pictures,
        values: &values(),
        titles: &StatusBarTitles {
            title: "A1".to_owned(),
            label: String::new(),
            author: "1 a".to_owned(),
        },
        widgets: &widgets(),
        carousel,
        level_tics,
        face: Face::Expression {
            expression: Expression::Straight(1),
            pain_level: 2,
        },
        screen_width,
    };
    scene.append(&mut sprites, &bars.bars[0]);
    sprites
}

/// Which pictures a HUD over the whole view shows on a 4:3 screen, and where.
fn places(elements: &str) -> Vec<(&'static str, [f32; 2])> {
    let sprites =
        paint(r#""height": 200, "fullscreenrender": true"#, elements, 320.0);
    let place =
        |it: &ScreenSprite| (PICTURES[it.image as usize].0, it.position);
    sprites.iter().map(place).collect()
}

fn graphic(patch: &str, place: [i32; 2], alignment: u32, rest: &str) -> String {
    let [x, y] = place;
    format!(
        r#"{{"graphic": {{"x": {x}, "y": {y}, "alignment": {alignment},
        "patch": "{patch}"{rest}}}}}"#
    )
}

#[test]
fn an_alignment_puts_a_part_of_a_picture_at_its_place() {
    let at = |alignment| places(&graphic("BOX", [100, 50], alignment, ""))[0].1;
    // Its offset is 2 to the left and 5 to the top.
    assert_eq!(at(0), [98.0, 45.0]);
    assert_eq!(at(0x10), [100.0, 45.0]);
    assert_eq!(at(0x20), [98.0, 50.0]);
    assert_eq!(at(0x1 | 0x4), [95.0, 40.0]);
    assert_eq!(at(0x2 | 0x8), [88.0, 25.0]);
}

#[test]
fn children_start_at_the_place_of_their_parent() {
    let child = graphic("TINY", [1, 2], 0, "");
    let rest = format!(r#", "children": [{child}]"#);
    // The parent's own alignment does not move them.
    let parent = graphic("BOX", [100, 50], 0x32, &rest);
    let expected = [("BOX", [90.0, 50.0]), ("TINY", [101.0, 52.0])];
    assert_eq!(places(&parent), expected);

    let hidden = r#", "conditions": [{"condition": 1, "param": 0}]"#;
    let rest = format!(r#"{hidden}, "children": [{child}]"#);
    assert_eq!(places(&graphic("BOX", [100, 50], 0, &rest)), []);
}

#[test]
fn a_canvas_aligns_all_of_its_children_together() {
    let canvas = |alignment: u32| {
        let children = [
            graphic("TINY", [0, 0], 0, ""),
            graphic("STKEYS3", [10, 4], 0, ""),
        ];
        let canvas = format!(
            r#"{{"canvas": {{"x": 100, "y": 50, "alignment": {alignment},
            "children": [{}]}}}}"#,
            children.join(",")
        );
        places(&canvas).into_iter().map(|it| it.1).collect::<Vec<_>>()
    };
    // Together they are 17 wide and 11 high.
    assert_eq!(canvas(0), [[100.0, 50.0], [110.0, 54.0]]);
    assert_eq!(canvas(0x5), [[92.0, 45.0], [102.0, 49.0]]);
    assert_eq!(canvas(0xa), [[83.0, 39.0], [93.0, 43.0]]);
}

/// A number, of which 14, 11 and 15 are the widths of 0, 1 and 7.
fn number(kind: u8, font: &str, length: u8, alignment: u32) -> String {
    format!(
        r#"{{"number": {{"x": 90, "y": 3, "alignment": {alignment},
        "font": "{font}", "type": {kind}, "param": 0,
        "maxlength": {length}}}}}"#
    )
}

#[test]
fn numbers_take_the_room_that_their_font_says() {
    let lefts = |number: String| {
        places(&number).into_iter().map(|it| it.1[0]).collect::<Vec<_>>()
    };
    // The picture of the 1 lies one to the right.
    assert_eq!(lefts(number(0, "zero", 3, 0)), [91.0, 104.0, 118.0]);
    assert_eq!(lefts(number(0, "widest", 3, 0)), [91.0, 105.0, 120.0]);
    assert_eq!(lefts(number(0, "own", 3, 0)), [91.0, 101.0, 115.0]);
    assert_eq!(lefts(number(0, "zero", 3, 0x2)), [49.0, 62.0, 76.0]);
    // In the middle, no offset counts.
    assert_eq!(lefts(number(0, "zero", 3, 0x1)), [69.0, 83.0, 97.0]);
}

#[test]
fn numbers_that_are_too_large_show_the_largest_one() {
    let digits = |number: i32, length| {
        let bars = bars(r#""height": 32"#, "");
        let art = StatusBarArt::new(&bars, &pictures(), mixing);
        let glyphs = art.number_fonts[0].glyphs(number, length, false);
        let ends = glyphs.iter().map(|it| it.name.as_str()[2..].to_owned());
        ends.collect::<String>().replace("NUM", "").replace("MINUS", "-")
    };
    assert_eq!(digits(0, 3), "0");
    assert_eq!(digits(1000, 3), "999");
    assert_eq!(digits(-1000, 3), "-99");
    assert_eq!(digits(-17, 3), "-17");
    assert_eq!(digits(-17, 1), "0");
    assert_eq!(digits(7, 0), "0");
    // The other digits have no pictures here.
    assert_eq!(digits(i32::MAX, 255), "177");
}

#[test]
fn a_percent_sign_follows_its_number() {
    let percent = r#"{"percent": {"x": 90, "y": 171, "alignment": 2,
        "font": "zero", "type": 1, "param": 0, "maxlength": 3}}"#;
    let expected = [
        ("STNUM7", [48.0, 171.0]),
        ("STNUM7", [62.0, 171.0]),
        ("STPRCNT", [76.0, 171.0]),
    ];
    assert_eq!(places(percent), expected);
}

#[test]
fn faces_and_their_background_show() {
    let elements = r#"{"facebackground": {"x": 143, "y": 170, "alignment": 0}},
        {"face": {"x": 143, "y": 168, "alignment": 0}}"#;
    let expected = [("STFB0", [143.0, 169.0]), ("STFST21", [148.0, 170.0])];
    assert_eq!(places(elements), expected);
}

#[test]
fn both_keys_fall_back_on_the_skull() {
    let key = |name| places(&graphic(name, [0, 0], 0, ""));
    assert_eq!(key("STKEYS6"), [("STKEYS3", [0.0, 0.0])]);
    assert_eq!(key("STKEYS7"), []);
    assert_eq!(key("NOTHING"), []);
}

#[test]
fn a_bar_keeps_to_the_bottom_and_a_hud_to_the_page() {
    let elements = [
        graphic("STBAR", [0, 0], 0, ""),
        graphic("TINY", [0, 0], 0x40, ""),
        graphic("TINY", [317, 0], 0x80, ""),
    ]
    .join(",");
    let place = |bar, width| {
        let sprites = paint(bar, &elements, width);
        let scale = sprites[0].scale[0];
        let places: Vec<_> = sprites.iter().map(|it| it.position).collect();
        (places, scale)
    };
    let bar = r#""height": 40"#;
    let hud = r#""height": 200, "fullscreenrender": true"#;
    // On wide screens two pictures go to the edges.
    let wide = [[50.0, 160.0], [0.0, 160.0], [417.0, 160.0]];
    assert_eq!(place(bar, 420.0), (wide.to_vec(), 1.0));
    let small = [[0.0, 160.0], [0.0, 160.0], [158.5, 160.0]];
    assert_eq!(place(bar, 160.0), (small.to_vec(), 0.5));
    let small = [[0.0, 50.0], [0.0, 50.0], [158.5, 50.0]];
    assert_eq!(place(hud, 160.0), (small.to_vec(), 0.5));
}

#[test]
fn a_crop_shows_a_part_of_a_picture() {
    // The box is 10 wide and 20 high.
    let cut = |crop: &str, alignment: u32| {
        let rest = format!(r#", "crop": {{{crop}}}"#);
        let elements = graphic("BOX", [100, 50], alignment | 0x30, &rest);
        let sprites = paint(
            r#""height": 200, "fullscreenrender": true"#,
            &elements,
            320.0,
        );
        sprites.first().map(|it| (it.position, it.part.unwrap()))
    };
    let part = cut(r#""width": 4, "height": 5, "left": 3, "top": 6"#, 0);
    assert_eq!(part, Some(([100.0, 50.0], [3, 6, 4, 5])));
    let rest = cut(r#""left": 3, "top": 6"#, 0);
    assert_eq!(rest, Some(([100.0, 50.0], [3, 6, 7, 14])));
    // The asked size counts, also where the picture ends.
    let beyond = cut(r#""width": 12, "height": 5, "left": -2, "top": 0"#, 2);
    assert_eq!(beyond, Some(([90.0, 50.0], [0, 0, 10, 5])));
    let middle = r#""width": 4, "height": 4, "left": -2, "center": true"#;
    assert_eq!(cut(middle, 1), Some(([98.0, 50.0], [3, 10, 4, 4])));
    assert_eq!(cut(r#""width": 4, "left": 10"#, 0), None);
}

#[test]
fn elements_can_let_the_view_through() {
    let shade = |rest| {
        paint(r#""height": 32"#, &graphic("BOX", [0, 0], 0, rest), 320.0)[0]
            .shade
    };
    assert_eq!(shade(""), ScreenShade::Plain);
    let usual = ScreenShade::PlainTranslucent(USUAL);
    assert_eq!(shade(r#", "translucency": true"#), usual);
    let half = ScreenShade::PlainTranslucent(HALF);
    assert_eq!(shade(r#", "tranmap": "HALF", "translucency": true"#), half);
    assert_eq!(shade(r#", "tranmap": "NONE""#), ScreenShade::Plain);
}

fn text(kind: u8, text: &str, font: &str, alignment: u32) -> String {
    format!(
        r#"{{"string": {{"x": 100, "y": 50, "alignment": {alignment},
        "type": {kind}, "data": "{text}", "font": "{font}"}}}}"#
    )
}

#[test]
fn texts_show_in_the_letters_of_their_font() {
    // A space is 4 wide, and so is a letter without a picture.
    let own = [
        ("DIG065", [100.0, 50.0]),
        ("DIG049", [110.0, 50.0]),
        ("DIG065", [117.0, 50.0]),
    ];
    assert_eq!(places(&text(0, "a 1?A", "own", 0)), own);
    let right = [("DIG049", [90.0, 43.0]), ("DIG065", [95.0, 43.0])];
    assert_eq!(places(&text(0, "1a", "zero", 0xa)), right);
    // Doom's letters stand in for a font without pictures.
    let missing = [("STCFN065", [100.0, 50.0]), ("STCFN049", [108.0, 50.0])];
    assert_eq!(places(&text(0, "A1", "missing", 0)), missing);
}

#[test]
fn texts_can_name_the_map() {
    let names = |kind| {
        let shown = places(&text(kind, "", "own", 0));
        shown.into_iter().map(|it| it.0).collect::<Vec<_>>()
    };
    assert_eq!(names(1), ["DIG065", "DIG049"]);
    assert!(names(2).is_empty());
    assert_eq!(names(3), ["DIG049", "DIG065"]);
}

#[test]
fn animations_follow_the_time_on_the_map() {
    // The first picture lasts 7 tics and the second one 14.
    let animation = r#"{"animation": {"x": 0, "y": 0, "alignment": 0,
        "frames": [{"lump": "TINY", "duration": 0.2},
            {"lump": "BOX", "duration": 0.4}]}}"#;
    let shown = |tics| {
        let sprites = paint_after(tics, r#""height": 32"#, animation, 320.0);
        PICTURES[sprites[0].image as usize].0
    };
    assert_eq!(
        [0, 6, 7, 20, 21].map(shown),
        ["TINY", "TINY", "BOX", "BOX", "TINY"]
    );
}

/// A list of a hidden box, a key 7 wide and high and a dot of 3.
fn list(horizontal: bool, alignment: u32) -> Vec<[f32; 2]> {
    let hidden = r#", "conditions": [{"condition": 1, "param": 0}]"#;
    let children = [
        graphic("BOX", [0, 0], 0, hidden),
        // Its own alignment does not count.
        graphic("STKEYS3", [0, 0], 0x8a, ""),
        graphic("TINY", [0, 0], 0, ""),
    ]
    .join(",");
    let list = format!(
        r#"{{"list": {{"x": 100, "y": 50, "alignment": {alignment},
        "horizontal": {horizontal}, "spacing": 2,
        "children": [{children}]}}}}"#
    );
    places(&list).into_iter().map(|it| it.1).collect()
}

#[test]
fn a_list_leaves_no_gap_for_what_does_not_show() {
    assert_eq!(list(true, 0), [[100.0, 50.0], [109.0, 50.0]]);
    assert_eq!(list(false, 0), [[100.0, 50.0], [100.0, 59.0]]);
    // As a whole it is 12 long. Each child is aligned across it by itself.
    assert_eq!(list(true, 0xa), [[88.0, 43.0], [97.0, 47.0]]);
    assert_eq!(list(false, 0x5), [[97.0, 44.0], [99.0, 53.0]]);
}

fn widget(widget: &str, alignment: u32, rest: &str) -> String {
    format!(
        r#"{{"component": {{"x": 100, "y": 50, "alignment": {alignment},
        "type": "{widget}", "font": "own"{rest}}}}}"#
    )
}

#[test]
fn widgets_show_their_parts_side_by_side_or_in_lines() {
    let line = [
        ("DIG065", [100.0, 50.0]),
        ("DIG049", [106.0, 50.0]),
        ("DIG065", [117.0, 50.0]),
        ("GREEN0", [123.0, 50.0]),
    ];
    assert_eq!(places(&widget("stat_totals", 0, "")), line);
    // Each line is 7 high, and ends at 100 by itself.
    let lines = [
        ("DIG065", [91.0, 36.0]),
        ("DIG049", [97.0, 36.0]),
        ("DIG065", [89.0, 43.0]),
        ("GREEN0", [95.0, 43.0]),
    ];
    let vertical = r#", "vertical": true"#;
    assert_eq!(places(&widget("stat_totals", 0xa, vertical)), lines);
    assert_eq!(places(&widget("time", 0, "")), []);
}

#[test]
fn the_title_of_a_map_comes_and_goes_at_its_start() {
    let title = widget("announce_level_title", 0, r#", "duration": 2"#);
    let shade = |tics| {
        let sprites = paint_after(tics, r#""height": 32"#, &title, 320.0);
        sprites.first().map(|it| it.shade)
    };
    let share = |front, back| {
        Some(ScreenShade::PlainTranslucent(Translucency { front, back }))
    };
    assert_eq!(shade(0), share(0.0, 1.0));
    assert_eq!(shade(9), Some(ScreenShade::Plain));
    assert_eq!(shade(70), Some(ScreenShade::Plain));
    assert_eq!(shade(104), share(1.0 - 34.0 / 35.0, 34.0 / 35.0));
    assert_eq!(shade(105), None);
}

#[test]
fn weapons_pass_by_around_the_middle_of_the_page() {
    let carousel = r#"{"carousel": {"x": 7, "y": 50, "alignment": 48}}"#;
    let expected = [
        ("TINY", [112.0, 50.0]),
        ("BOX", [176.0, 50.0]),
        ("TINY", [304.0, 50.0]),
    ];
    assert_eq!(places(carousel), expected);
}

#[test]
fn a_weapon_without_an_icon_shows_small_as_the_player_holds_it() {
    let held = |name| {
        let held = LumpName::parse(name).ok();
        let weapon = StatusBarIcon { held, ..StatusBarIcon::default() };
        let weapons = vec![StatusBarIcon::default(), weapon];
        StatusBarCarousel { weapons, chosen: 1, away: 0.0 }
    };
    let show = |name, alignment| {
        let element = format!(
            r#"{{"carousel": {{"x": 0, "y": 50, "alignment": {alignment}}}}}"#
        );
        let bar = r#""height": 200, "fullscreenrender": true"#;
        let sprites = paint_weapons(&held(name), 0, bar, &element, 320.0);
        let [sprite] = &sprites[..] else {
            panic!("{} sprites", sprites.len())
        };
        (sprite.position, sprite.scale)
    };
    // As tall as allowed, or as wide, but never larger than it is.
    assert_eq!(show("HIGH", 0), ([150.0, 26.0], [0.5; 2]));
    assert_eq!(show("HIGH", 5), ([150.0, 38.0], [0.5; 2]));
    assert_eq!(show("WIDE", 0), ([128.0, 30.0], [0.5; 2]));
    assert_eq!(show("TINY", 48), ([160.0, 50.0], [1.0; 2]));
}

#[test]
fn a_patch_can_name_the_icon_of_a_weapon() {
    let names = |number, icon| {
        let icon = LumpName::parse(icon).unwrap();
        let icon = StatusBarIcon::new(number, icon, None);
        icon.names().map(|it| it.as_str().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(names(2, "SMUNKN"), ["SMSHOT0", "SMSHOT1", "SHOTA0"]);
    assert_eq!(names(2, "SMSHOT"), names(2, "SMUNKN"));
    assert_eq!(names(0, "SMUNKN"), ["SMFIST0", "SMFIST1"]);
    assert_eq!(names(2, "SMMINE"), ["SMMINE0", "SMMINE1"]);
    assert_eq!(names(100, "SMUNKN"), ["SMUNKN0", "SMUNKN1"]);
}

#[test]
fn a_small_map_moves_with_what_is_around_it() {
    let minimap = |place: &str, rest: &str| {
        format!(
            r#"{{"minimap": {{{place}, "width": 72, "height": 60{rest}}}}}"#
        )
    };
    let show = |elements: &str| {
        let bars = bars(r#""height": 200, "fullscreenrender": true"#, elements);
        let pictures = ScreenPictures::default();
        let mut sprites = Vec::new();
        let scene = StatusBarScene {
            art: &StatusBarArt::new(&bars, &pictures, mixing),
            pictures: &pictures,
            values: &values(),
            titles: &StatusBarTitles::default(),
            widgets: &[],
            carousel: &StatusBarCarousel::default(),
            level_tics: 0,
            face: Face::Dead,
            screen_width: 320.0,
        };
        let map = scene.append(&mut sprites, &bars.bars[0]);
        assert!(sprites.iter().all(|it| it.shade == ScreenShade::SmallMap));
        let places = sprites.iter().map(|it| (it.position, it.scale));
        (map, places.collect::<Vec<_>>())
    };
    let size = [72.0, 60.0];
    let usual = StatusBarMinimap { units_across: 1024.0, darkness: 0.0 };
    let at = r#""x": 100, "y": 90, "alignment": 0"#;
    assert_eq!(
        show(&minimap(at, "")),
        (Some(usual), vec![([100.0, 90.0], size)])
    );
    // Right and bottom, twice as much of the map on black. The second one of
    // a bar does not show.
    let end = r#""x": 100, "y": 90, "alignment": 10"#;
    let both =
        [minimap(end, r#", "scale": 2.0, "background": 2"#), minimap(at, "")];
    let black = StatusBarMinimap { units_across: 2048.0, darkness: 1.0 };
    assert_eq!(
        show(&both.join(",")),
        (Some(black), vec![([28.0, 30.0], size)])
    );
    let canvas = format!(
        r#"{{"canvas": {{"x": 200, "y": 0, "alignment": 2,
        "children": [{}]}}}}"#,
        minimap(at, "")
    );
    assert_eq!(show(&canvas).1, [([128.0, 90.0], size)]);
}
