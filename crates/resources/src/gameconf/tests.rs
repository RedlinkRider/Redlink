use redlink_definitions::LumpName;

use super::{Executable, GameConf, GameMode};

fn parse(data: &str) -> (GameConf, Vec<String>) {
    let lump = format!(
        "{{\"type\": \"gameconf\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}},\n\"data\": {{\n{data}\n}}}}"
    );
    GameConf::parse(lump.as_bytes()).unwrap()
}

#[test]
fn every_field_is_read() {
    let (conf, problems) = parse(
        r#""title": "T", "author": "A", "description": "D", "version": "2b",
        "iwad": "DOOM2.WAD", "pwads": ["one.wad", "two.wad"],
        "playertranslations": ["a", "b", "c", "t_magenta"], "wadtranslation": "tran",
        "executable": "complevel9", "mode": "retail", "comment": 3,
        "options": "comp_soul 1\ncomp_vile 0""#,
    );
    assert_eq!(problems, [""; 0]);
    let lump = |name| LumpName::parse(name).unwrap();
    let expected = GameConf {
        title: Some("T".to_owned()),
        author: Some("A".to_owned()),
        description: Some("D".to_owned()),
        version: Some("2b".to_owned()),
        iwad: Some("DOOM2.WAD".to_owned()),
        pwads: vec!["one.wad".to_owned(), "two.wad".to_owned()],
        player_translations: ["A", "B", "C", "T_MAGENT"].map(lump).to_vec(),
        wad_translation: Some(lump("TRAN")),
        executable: Some(Executable::Complevel9),
        mode: Some(GameMode::Retail),
        options: "comp_soul 1\ncomp_vile 0".to_owned(),
    };
    assert_eq!(conf, expected);
}

#[test]
fn empty_fields_say_nothing_even_unknown_ones() {
    let nothing = parse(r#""title": null, "iwad": null, "pwadfiles": null"#);
    assert_eq!(nothing, (GameConf::default(), vec![]));
}

#[test]
fn bad_fields_are_left_out_and_named_with_their_line() {
    let (conf, mut problems) = parse(
        r#""title": 7,
        "iwad": "games/doom2.wad",
        "pwads": ["good.wad", "..\\bad.wad"],
        "playertranslations": ["A", "B", "C"],
        "wadtranslation": "MUCH_TOO_LONG",
        "executable": "doom3",
        "mode": "shareware",
        "pwadfiles": [],
        "author": "kept""#,
    );
    let expected =
        GameConf { author: Some("kept".to_owned()), ..GameConf::default() };
    assert_eq!(conf, expected);
    problems.sort();
    let unknown = "has a value the specification does not know";
    let folders = "needs file names without folders";
    assert_eq!(
        problems,
        [
            format!("line 10: `mode` {unknown}"),
            "line 11: `pwadfiles` is not supported".to_owned(),
            "line 4: `title` needs a text".to_owned(),
            format!("line 5: `iwad` {folders}"),
            format!("line 6: `pwads` {folders}"),
            "line 7: `playertranslations` needs at least four names".to_owned(),
            "line 8: `wadtranslation` needs the names of lumps".to_owned(),
            format!("line 9: `executable` {unknown}"),
        ]
    );
}

#[test]
fn later_wads_replace_texts_and_add_wads_and_options() {
    let (mut conf, _) = parse(
        r#""title": "First", "iwad": "doom.wad", "pwads": ["a.wad"],
        "executable": "id24", "mode": "registered", "options": "a 1",
        "playertranslations": ["A", "B", "C", "D"]"#,
    );
    let (later, _) = parse(
        r#""title": "Second", "pwads": ["b.wad"], "executable": "mbf",
        "mode": "commercial", "options": "b 1""#,
    );
    conf.add(later);
    assert_eq!(conf.title.as_deref(), Some("Second"));
    assert_eq!(conf.iwad.as_deref(), Some("doom.wad"));
    assert_eq!(conf.pwads, ["a.wad", "b.wad"]);
    assert_eq!(conf.executable, Some(Executable::Id24));
    assert_eq!(conf.mode, Some(GameMode::Commercial));
    assert_eq!(conf.options, "a 1\nb 1");
    assert_eq!(conf.player_translations.len(), 4);
}

#[test]
fn a_broken_lump_asks_for_nothing() {
    let conf = GameConf::read("broken.wad", b"iwad = doom2.wad");
    assert_eq!(conf, GameConf::default());
}
