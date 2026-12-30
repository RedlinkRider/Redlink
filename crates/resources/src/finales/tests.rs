use redlink_definitions::{FinaleDefinition, FinaleKind, SoundId};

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
fn an_ending_that_cannot_show_is_left_out() {
    for (fields, expected) in [
        (r#""type": 3"#, "`type` needs to be 0 or 1"),
        (r#""type": 1"#, "`bunny` is missing"),
        (r#""type": 1, "bunny": {}"#, "`stitchimage` needs the name of a lump"),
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
