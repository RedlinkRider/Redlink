use super::{PaletteTranslation, PlayerBack};
use crate::tests::wad;
use crate::{GameConf, LumpName, ResourceStore};

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

fn lump(fields: &str) -> String {
    format!(
        "{{\"type\": \"translation\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}}, \"data\": {{\n{fields}\n}}}}"
    )
}

/// A table that turns every color into the next one.
fn next() -> String {
    let table: Vec<_> = (1..=256).map(|it| (it % 256).to_string()).collect();
    format!("[{}]", table.join(", "))
}

#[test]
fn a_lump_gives_its_table_and_pictures() {
    let text = lump(&format!(
        "\"name\": \"COLOR_NEXT\", \"sbarback\": \"STFB1\",\n\
         \"sbartranslate\": true, \"interback\": null,\n\
         \"intertranslate\": false, \"table\": {}",
        next()
    ));
    let (read, problems) = PaletteTranslation::parse(text.as_bytes()).unwrap();
    let read = read.unwrap();
    assert_eq!(problems, [""; 0]);
    assert_eq!(read.name.as_deref(), Some("COLOR_NEXT"));
    let picture = Some(name("STFB1"));
    let back = PlayerBack { picture, translated: true };
    assert_eq!(read.status_bar_back, back);
    assert_eq!(read.intermission_back, PlayerBack::default());
    assert_eq!(read.table[..3], [1, 2, 3]);
    assert_eq!(read.table[255], 0);
}

#[test]
fn mistakes_are_named_with_their_lines() {
    let text = lump(&format!(
        "\"name\": 7,\n\"sbarback\": \"MUCH_TOO_LONG\",\n\
         \"sbartranslate\": 1,\n\"hue\": 3,\n\"table\": {}",
        next()
    ));
    let (read, problems) = PaletteTranslation::parse(text.as_bytes()).unwrap();
    assert!(read.is_some());
    assert_eq!(
        problems,
        [
            "line 6: `hue` is not supported",
            "line 3: `name` needs a name",
            "line 4: `sbarback` needs the name of a lump",
            "line 5: `sbartranslate` needs to be true or false",
        ]
    );
    let expected = "line 3: `table` needs 256 numbers from 0 to 255";
    let long = next().replace('[', "[0, ");
    for table in ["[1, 2]", "7", &long, &next().replace("255", "256")] {
        let text = lump(&format!("\"table\": {table}"));
        let (read, problems) =
            PaletteTranslation::parse(text.as_bytes()).unwrap();
        assert_eq!((read, problems), (None, vec![expected.to_owned()]));
    }
    let (read, problems) =
        PaletteTranslation::parse(lump("").as_bytes()).unwrap();
    assert_eq!((read, problems), (None, vec!["it has no `table`".to_owned()]));
}

#[test]
fn built_in_tables_only_change_the_greens_of_the_player() {
    let store = ResourceStore::new();
    let table = |lump| store.palette_translation(name(lump)).unwrap().table;
    let ranges = [
        ("T_GREEN", 0x70, 0x7f),
        ("T_INDIGO", 0x60, 0x6f),
        ("T_BROWN", 0x40, 0x4f),
        ("T_RED", 0x20, 0x2f),
        ("T_YELLOW", 160, 167),
        ("T_BLUE", 196, 207),
        ("T_NAVY", 240, 247),
        ("T_MAGENT", 250, 255),
    ];
    for (lump, first, last) in ranges {
        let table = table(lump);
        assert_eq!([table[0x70], table[0x7f]], [first, last], "{lump}");
        assert!(table[0x70..0x80].is_sorted(), "{lump}");
        for index in (0..0x70).chain(0x80..=0xff) {
            assert_eq!(usize::from(table[index]), index, "{lump}");
        }
    }
    // The original's rule: the same place in another row of colors.
    let brown = table("T_BROWN");
    assert!(brown[0x70..0x80].iter().copied().eq(0x40..0x50));
    assert_eq!(store.palette_translation(name("T_PINK")), None);
    let blue = store.palette_translation(name("T_BLUE")).unwrap();
    let back =
        |picture| PlayerBack { picture: Some(name(picture)), translated: true };
    assert_eq!(blue.status_bar_back, back("STFB0"));
    assert_eq!(blue.intermission_back, back("STPB0"));
}

#[test]
fn lumps_replace_built_in_tables_and_game_conf_names_those_of_players() {
    let mut store = ResourceStore::new();
    let text = lump(&format!("\"table\": {}", next()));
    let lumps: &[(&str, &[u8])] =
        &[("T_RED", text.as_bytes()), ("BROKEN", b"{}")];
    store.mount_wad_bytes("colors.wad", wad(lumps)).unwrap();
    let red = store.palette_translation(name("T_RED")).unwrap();
    assert_eq!(red.table[0], 1);
    assert_eq!(store.palette_translation(name("BROKEN")), None);

    let players = |store: &ResourceStore| {
        [0, 1, 2, 3, 4, 8].map(|number| store.player_translation(number))
    };
    let names = ["T_GREEN", "T_INDIGO", "T_BROWN", "T_RED", "T_YELLOW"];
    let expected: Vec<_> =
        names.iter().map(|it| Some(name(it))).chain([None]).collect();
    assert_eq!(players(&store)[..], expected);
    store.game_conf = GameConf {
        player_translations: ["A", "B", "C", "D"].map(name).to_vec(),
        ..GameConf::default()
    };
    let expected = ["A", "B", "C", "D", "A", "A"].map(|it| Some(name(it)));
    assert_eq!(players(&store), expected);
}

#[test]
fn the_text_colors_of_boom_need_no_lump() {
    let mut store = ResourceStore::new();
    let table = |store: &ResourceStore, table| {
        store.palette_translation(name(table)).unwrap().table
    };
    let gold = table(&store, "CRGOLD");
    assert_eq!(
        [gold[176], gold[177], gold[178], gold[191]],
        [160, 160, 161, 167]
    );
    assert_eq!([gold[45], gold[47], gold[46]], [167, 167, 46]);
    let tan = table(&store, "CRTAN");
    assert_eq!([tan[176], tan[177], tan[191]], [48, 50, 78]);
    let purple = table(&store, "CRPURPLE");
    assert_eq!([purple[176], purple[191]], [251, 254]);

    // A WAD can bring its own, as Boom does.
    let own = [7; 256];
    store.mount_wad_bytes("own.wad", wad(&[("CRGOLD", &own)])).unwrap();
    assert_eq!(table(&store, "CRGOLD"), own);
}
