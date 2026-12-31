use super::{
    GlyphSpacing, MinimapBackground, StatusBarAlign, StatusBarCondition,
    StatusBarCrop, StatusBarElementKind, StatusBarFrame, StatusBarNumber,
    StatusBarTest, StatusBarText, StatusBarWidget, StatusBars, WideSide, read,
};
use crate::tests::wad;
use crate::{LumpName, ResourceStore};

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// A lump with a font on line 2 and one bar, whose elements start on line 4.
fn lump(elements: &str) -> String {
    format!(
        "{{\"type\": \"statusbar\", \"version\": \"1.0.0\", \"data\": {{\n\
         \"numberfonts\": [{{\"name\": \"Red\", \"type\": 0, \"stem\": \"STT\"}}],\n\
         \"statusbars\": [{{\"height\": 32, \"children\": [\n{elements}\n]}}]}}}}"
    )
}

fn read_elements(elements: &[&str]) -> (StatusBars, Vec<String>) {
    read(lump(&elements.join(",\n")).as_bytes()).unwrap()
}

/// What is left of the elements, with what is wrong with the others.
fn kinds(elements: &[&str]) -> (Vec<StatusBarElementKind>, Vec<String>) {
    let (bars, problems) = read_elements(elements);
    let kinds = bars.bars[0].elements.iter().map(|it| it.kind.clone());
    (kinds.collect(), problems)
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
fn elements_have_places_colors_and_children() {
    let (bars, problems) = read_elements(&[r#"{"canvas": {
        "x": 5, "y": -7, "alignment": 0, "tranmap": null, "children": [
            {"graphic": {"x": 1, "patch": "stbar", "alignment": 121,
             "translucency": true, "tranmap": "GLASS", "translation": "T_MAGENTA"}}]}}"#]);
    assert_eq!(problems, [""; 0]);
    let [canvas] = &bars.bars[0].elements[..] else { panic!("one element") };
    assert_eq!(canvas.kind, StatusBarElementKind::Canvas);
    assert_eq!(canvas.position, [5, -7]);
    assert_eq!((canvas.transparency, canvas.translation), (None, None));
    assert!(!canvas.translucent && canvas.alignment.side.is_none());
    let [graphic] = &canvas.children[..] else { panic!("one child") };
    let patch = name("STBAR");
    assert_eq!(
        graphic.kind,
        StatusBarElementKind::Graphic { patch, crop: None }
    );
    assert_eq!(graphic.position, [1, 0]);
    let alignment = graphic.alignment;
    assert_eq!(alignment.across, StatusBarAlign::Middle);
    assert_eq!(alignment.down, StatusBarAlign::End);
    assert_eq!(alignment.ignores_offsets, [true, true]);
    assert_eq!(alignment.side, Some(WideSide::Left));
    assert!(graphic.translucent);
    assert_eq!(graphic.transparency, Some(name("GLASS")));
    assert_eq!(graphic.translation, Some(name("T_MAGENT")));
}

#[test]
fn every_kind_of_element_is_read() {
    let (kinds, problems) = kinds(&[
        r#"{"face": {}}"#,
        r#"{"facebackground": {}}"#,
        r#"{"animation": {"frames": [
            {"lump": "A", "duration": 0.5}, {"lump": "B", "duration": 0}]}}"#,
        r#"{"number": {"font": "red", "type": 3, "param": 2, "maxlength": 3}}"#,
        r#"{"percent": {"font": "Red", "type": 0, "maxlength": 2}}"#,
    ]);
    assert_eq!(problems, [""; 0]);
    assert_eq!(
        kinds,
        [
            StatusBarElementKind::Face { crop: None },
            StatusBarElementKind::FaceBackground { crop: None },
            StatusBarElementKind::Animation {
                frames: vec![
                    // 17.5 tics.
                    StatusBarFrame { patch: name("A"), tics: 18 },
                    StatusBarFrame { patch: name("B"), tics: 1 },
                ],
            },
            StatusBarElementKind::Number {
                number: StatusBarNumber::Ammo(2),
                font: 0,
                max_length: 3,
                percent: false,
            },
            StatusBarElementKind::Number {
                number: StatusBarNumber::Health,
                font: 0,
                max_length: 2,
                percent: true,
            },
        ]
    );
}

/// What an element becomes beside a font for texts, or what is wrong.
fn added(element: &str) -> Result<StatusBarElementKind, String> {
    let text = lump(element).replace(
        "\"statusbars\"",
        r#""hudfonts": [{"name": "Small", "type": 2, "stem": "STCFN"}], "statusbars""#,
    );
    let (mut bars, mut problems) = read(text.as_bytes()).unwrap();
    match problems.pop() {
        Some(problem) => {
            let problem =
                problem.strip_prefix("line 4: an element is left out: ");
            Err(problem.unwrap().to_owned())
        }
        None => Ok(bars.bars.remove(0).elements.remove(0).kind),
    }
}

#[test]
fn the_elements_of_version_1_2_are_read() {
    use StatusBarElementKind as Kind;
    for (element, expected) in [
        (
            r#"{"list": {"name": "Row", "horizontal": true, "spacing": -2}}"#,
            Kind::List { horizontal: true, spacing: -2 },
        ),
        (r#"{"list": {}}"#, Kind::List { horizontal: false, spacing: 0 }),
        (
            r#"{"string": {"type": 0, "data": "Ammo", "font": "small"}}"#,
            Kind::Text { text: StatusBarText::Fixed("Ammo".into()), font: 0 },
        ),
        (
            r#"{"string": {"type": 3, "data": null, "font": "Small"}}"#,
            Kind::Text { text: StatusBarText::MapAuthor, font: 0 },
        ),
        (
            r#"{"component": {"type": "message", "font": "Small",
                "duration": 4.0}}"#,
            Kind::Widget {
                widget: StatusBarWidget::Message,
                font: 0,
                vertical: false,
                tics: Some(140),
            },
        ),
        (
            r#"{"component": {"type": "Stat_Totals", "font": "Small",
                "vertical": true}}"#,
            Kind::Widget {
                widget: StatusBarWidget::StatTotals,
                font: 0,
                vertical: true,
                tics: None,
            },
        ),
        (
            r#"{"face": {"crop": {"width": 20, "top": -4, "center": true}}}"#,
            Kind::Face {
                crop: Some(StatusBarCrop {
                    width: Some(20),
                    height: None,
                    from: [0, -4],
                    centered: true,
                }),
            },
        ),
        (r#"{"carousel": {}}"#, Kind::Carousel),
        (
            r#"{"minimap": {"width": 80, "height": 60, "background": 1}}"#,
            Kind::Minimap {
                size: [80, 60],
                background: MinimapBackground::Dark,
                scale: 1.0,
            },
        ),
        (
            r#"{"number": {"font": "Red", "type": 17, "param": 5,
                "maxlength": 3}}"#,
            Kind::Number {
                number: StatusBarNumber::PowerSeconds(5),
                font: 0,
                max_length: 3,
                percent: false,
            },
        ),
    ] {
        assert_eq!(added(element), Ok(expected), "{element}");
    }
}

#[test]
fn bad_elements_of_version_1_2_say_what_is_wrong() {
    for (element, expected) in [
        (r#"{"list": {"horizontal": 1}}"#, "`horizontal` needs true or false"),
        (r#"{"string": {"type": 0, "font": "Small"}}"#, "`data` needs a text"),
        (
            r#"{"string": {"type": 4, "font": "Small"}}"#,
            "`type` needs to be from 0 to 3",
        ),
        (r#"{"face": {"crop": 7}}"#, "`crop` needs fields"),
        (
            r#"{"face": {"crop": {"width": -1}}}"#,
            "`width` needs a number above 0",
        ),
        // A font for numbers is none for texts.
        (r#"{"string": {"type": 1, "font": "Red"}}"#, "there is no font `Red`"),
        (r#"{"component": {"font": "Small"}}"#, "`type` needs a text"),
        (
            r#"{"component": {"type": "clock", "font": "Small"}}"#,
            "there is no component `clock`",
        ),
        (
            r#"{"minimap": {"width": 0, "height": 60}}"#,
            "`width` needs a number above 0",
        ),
        (
            r#"{"minimap": {"width": 9, "height": 9, "background": 3}}"#,
            "`background` needs to be 0, 1 or 2",
        ),
        (
            r#"{"minimap": {"width": 9, "height": 9, "scale": 0}}"#,
            "`scale` needs a number above 0",
        ),
    ] {
        assert_eq!(added(element), Err(expected.to_owned()), "{element}");
    }
}

#[test]
fn a_bad_element_is_left_out_with_its_line() {
    let (kinds, problems) = kinds(&[
        r#"{"face": {}}"#,
        "7",
        r#"{"window": {}, "door": {}}"#,
        r#"{"graphic": {}}"#,
        r#"{"face": {"x": 1.5}}"#,
        r#"{"animation": {"frames": []}}"#,
        r#"{"number": {"font": "Red", "type": 99}}"#,
        r#"{"number": {"font": "Blue", "type": 0}}"#,
        r#"{"number": {"font": "Red", "type": 0, "maxlength": -1}}"#,
        "{\"canvas\": {\"children\": [\n{\"face\": {\"size\": 1}},\n\
         {\"face\": {\"size\": 1}},\n{\"face\": 0}]}}",
        r#"{"canvas": {"children": 7}}"#,
    ]);
    // Only the bad child is missing, not the canvas around it.
    let left = [
        StatusBarElementKind::Face { crop: None },
        StatusBarElementKind::Canvas,
        StatusBarElementKind::Canvas,
    ];
    assert_eq!(kinds, left);
    let expected = [
        "5: an element is left out: it needs fields",
        "6: an element is left out: no known kind in `door`, `window`",
        "7: an element is left out: `patch` needs the name of a lump",
        "8: an element is left out: `x` needs a whole number",
        "9: an element is left out: `frames` needs a list",
        "10: an element is left out: `type` needs to be from 0 to 17",
        "11: an element is left out: there is no font `Blue`",
        "12: an element is left out: `maxlength` needs a small number",
        // The second one like it is not reported again.
        "14: `size` is not supported",
        "16: an element is left out: no known kind in `face`",
        "17: `children` needs a list",
    ]
    .map(|it| format!("line {it}"));
    assert_eq!(problems, expected);
}

/// The conditions of an element that has only this one.
fn condition(fields: &str) -> (Vec<StatusBarCondition>, Vec<String>) {
    let face = format!(r#"{{"face": {{"conditions": [{{{fields}}}]}}}}"#);
    let (bars, problems) = read_elements(&[&face]);
    let elements = bars.bars[0].elements.iter();
    (elements.flat_map(|it| it.conditions.clone()).collect(), problems)
}

#[test]
fn every_condition_has_a_question_and_an_answer() {
    use StatusBarNumber as Number;
    use StatusBarTest as Test;
    let at_least = |number| Test::AtLeast(number, 1);
    let automap = Test::Automap { open: true, overlay: false, closed: false };
    let picture = Test::PictureExists(Some(name("STBAR")));
    let widget = Test::WidgetShown(StatusBarWidget::Time);
    let expected = [
        (Test::WeaponOwned(1), "0 !22"),
        (Test::WeaponReady(1), "1 !2"),
        (Test::WeaponUsesAmmo(1), "3"),
        (Test::ReadyWeaponUsesAmmo, "4"),
        (Test::ReadyAmmoIs(1), "5"),
        (Test::SlotOwned(1), "6 !7"),
        (Test::SlotReady(1), "8 !9"),
        (Test::ItemHeld(1), "10 !11"),
        (Test::FeatureLevel(1), "12 !13"),
        (Test::Session(1), "14 !15"),
        (Test::GameMode(1), "16 !17"),
        (Test::Compact, "18"),
        (automap, "19"),
        (widget, "20 !21"),
        (at_least(Number::Health), "23 !24"),
        (at_least(Number::HealthPercent), "25 !26"),
        (at_least(Number::Armor), "27 !28"),
        (at_least(Number::ArmorPercent), "29 !30"),
        (at_least(Number::ReadyAmmo), "31 !32"),
        (at_least(Number::ReadyAmmoPercent), "33 !34"),
        (at_least(Number::Ammo(2)), "35 !36"),
        (at_least(Number::AmmoPercent(2)), "37 !38"),
        (Test::Wide, "39"),
        (Test::Episode(1), "40"),
        (at_least(Number::Level), "41 !42"),
        (picture, "44 !43"),
        (at_least(Number::Kills), "46 !45"),
        (at_least(Number::Items), "48 !47"),
        (at_least(Number::Secrets), "50 !49"),
        (at_least(Number::KillsPercent), "52 !51"),
        (at_least(Number::ItemsPercent), "54 !53"),
        (at_least(Number::SecretsPercent), "56 !55"),
        (at_least(Number::PowerSeconds(2)), "58 !57"),
        (at_least(Number::PowerPercent(2)), "60 !59"),
    ];
    let mut seen = 0;
    for (test, kinds) in expected {
        for kind in kinds.split(' ') {
            let (kind, expected) = match kind.strip_prefix('!') {
                Some(kind) => (kind, false),
                None => (kind, true),
            };
            let text = if test == picture { "stbar" } else { "time" };
            let (conditions, problems) = condition(&format!(
                r#""condition": {kind}, "param": 1, "param2": 2,
                    "param_string": "{text}""#
            ));
            assert_eq!(problems, [""; 0], "{kind}");
            let expected = StatusBarCondition { test, expected };
            assert_eq!(conditions, [expected], "{kind}");
            seen += 1;
        }
    }
    assert_eq!(seen, 61);
    // Without a parameter it counts as 0.
    let expected = StatusBarCondition { test: Test::Wide, expected: false };
    assert_eq!(condition(r#""condition": 39"#).0, [expected]);
}

#[test]
fn a_bad_condition_costs_its_element() {
    let kinds = [
        (r#""condition": 61"#, "`condition` needs to be from 0 to 60"),
        (r#""condition": 18, "param": 2"#, "`param` needs to be 0 or 1"),
        (r#""condition": 0, "param": "x""#, "`param` needs a whole number"),
        (r#""condition": 20"#, "`param_string` needs a text"),
    ];
    for (fields, problem) in kinds {
        let expected = [
            format!("line 4: a condition is left out: {problem}"),
            "line 4: an element is left out: it needs all its conditions"
                .to_owned(),
        ];
        assert_eq!(condition(fields), (Vec::new(), expected.to_vec()));
    }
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
