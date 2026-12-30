use redlink_definitions::{CastFrame, FinaleDefinition, FinaleKind, SoundId};

use super::read;
use crate::LumpName;

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

fn lump(fields: &str) -> (Option<FinaleDefinition>, Vec<String>) {
    let text = format!(
        "{{\"type\": \"finale\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}}, \"data\": {{\n\
         \"music\": \"D_VICTOR\", \"background\": \"CREDIT\",\n{fields}\n}}}}"
    );
    read(text.as_bytes()).unwrap()
}

/// A frame with a picture and more fields.
fn frame(more: &str) -> String {
    format!(r#"{{"lump": "TROOA1", "duration": 0.1 {more}}}"#)
}

#[test]
fn a_picture_ends_the_game_and_its_song_loops() {
    let (finale, problems) = lump(r#""type": 0, "bunny": null"#);
    assert_eq!(problems, [""; 0]);
    let expected = FinaleDefinition {
        background: name("CREDIT"),
        music: name("D_VICTOR"),
        music_loops: true,
        goes_on: false,
        kind: FinaleKind::Picture,
    };
    assert_eq!(finale, Some(expected));
}

#[test]
fn the_bunnys_page_names_its_closing_pictures() {
    let (finale, problems) = lump(
        r#""type": 1, "donextmap": true, "bunny": {
            "stitchimage": "PFUB2", "overlay": "END%i", "overlaycount": 3,
            "overlaysound": 1, "overlayx": 108, "overlayy": -4
        }"#,
    );
    assert_eq!(problems, [""; 0]);
    let finale = finale.unwrap();
    assert!(finale.goes_on && !finale.music_loops);
    let FinaleKind::BunnyScroll(bunny) = finale.kind else {
        panic!("not the bunny's page")
    };
    assert_eq!(bunny.other_picture, name("PFUB2"));
    let closing = ["END0", "END1", "END2"].map(name);
    assert_eq!(bunny.closing_pictures, closing);
    assert_eq!(bunny.sound, Some(SoundId(1)));
    assert_eq!(bunny.position, [108, -4]);
}

#[test]
fn a_cast_has_names_sounds_and_frames() {
    let whole = frame(
        r#", "flipped": true, "sound": 7, "translation": "T_MAGENTA",
            "tranmap": "GLASS""#,
    );
    let quick = r#"{"lump": "TROOB1", "duration": 0, "sound": 0,
        "translation": null, "tranmap": ""}"#;
    // Both names of the list count.
    for key in ["castanims", "castmembers"] {
        let (finale, problems) = lump(&format!(
            r#""type": 2, "musicloops": false, "castrollcall": {{"{key}": [{{
                "name": "CC_IMP", "alertsound": 39,
                "aliveframes": [{whole}, {quick}], "deathframes": []
            }}]}}"#
        ));
        assert_eq!(problems, [""; 0]);
        let finale = finale.unwrap();
        assert!(!finale.music_loops);
        let FinaleKind::CastCall(cast) = finale.kind else {
            panic!("not a cast call")
        };
        let [imp] = &cast[..] else { panic!("one member") };
        assert_eq!(imp.name, "CC_IMP");
        assert_eq!(imp.alert_sound, Some(SoundId(39)));
        let first = CastFrame {
            picture: name("TROOA1"),
            mirrored: true,
            // 3.5 tics.
            tics: 4,
            sound: Some(SoundId(7)),
            translation: Some(name("T_MAGENT")),
            transparency: Some(name("GLASS")),
        };
        let second = CastFrame {
            picture: name("TROOB1"),
            mirrored: false,
            tics: 1,
            sound: None,
            translation: None,
            transparency: None,
        };
        assert_eq!(imp.alive, [first, second]);
        assert_eq!(imp.death, []);
    }
}

#[test]
fn a_bad_member_is_left_out_and_the_others_stay() {
    let sound = frame("");
    let (finale, problems) = lump(&format!(
        r#""type": 2, "bunny": {{}}, "castrollcall": {{"castanims": [
            {{"name": "A", "aliveframes": [{sound}, {{"lump": "TROOA1"}}]}},
            {{"name": "B", "aliveframes": []}},
            {{"aliveframes": [{sound}]}},
            {{"name": "D", "aliveframes": [{sound}]}},
            7
        ]}}"#
    ));
    let FinaleKind::CastCall(cast) = finale.unwrap().kind else {
        panic!("not a cast call")
    };
    let names: Vec<_> = cast.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["D"]);
    let left_out = "one of `castanims` is left out:";
    assert_eq!(
        problems,
        [
            format!(
                "line 5: {left_out} `aliveframes` number 2: \
                 `duration` needs a number"
            ),
            format!("line 6: {left_out} it has no `aliveframes`"),
            format!("line 7: {left_out} `name` needs a text"),
            format!("line 9: {left_out} it needs fields"),
            "line 4: `bunny` does not fit `type`".to_owned(),
        ]
    );
}

#[test]
fn an_ending_that_cannot_show_is_left_out() {
    for (fields, expected) in [
        (r#""type": 3"#, "`type` needs to be 0, 1 or 2"),
        (r#""type": 1"#, "`bunny` is missing"),
        (r#""type": 1, "bunny": {}"#, "`stitchimage` needs the name of a lump"),
        (
            r#""type": 2, "castrollcall": {}"#,
            "`castrollcall` needs a list `castanims`",
        ),
        (
            r#""type": 2, "castrollcall": {"castanims": []}"#,
            "`castanims` has nobody to show",
        ),
        (
            r#""type": 0, "donextmap": 1"#,
            "`donextmap` needs to be true or false",
        ),
    ] {
        let (finale, problems) = lump(fields);
        assert_eq!(finale, None, "{fields}");
        let expected = format!("the ending is left out: {expected}");
        assert_eq!(problems, [expected], "{fields}");
    }
    assert!(read(b"{}").is_err());
}
