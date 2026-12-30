use super::*;

/// The skies of a lump with this `data`, which starts on line 4.
fn parse(data: &str) -> (SkyDefinitions, Vec<String>) {
    let lump = format!(
        "{{\"type\": \"skydefs\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}},\n\"data\": {{\n{data}\n}}}}"
    );
    SkyDefinitions::parse(lump.as_bytes()).unwrap()
}

/// A plain sky, with `changes` to its fields.
fn sky_with(changes: &[(&str, &str)]) -> String {
    let mut fields = BTreeMap::from([
        ("type", "0"),
        ("name", "\"SKY1\""),
        ("mid", "100"),
        ("scrollx", "0"),
        ("scrolly", "0"),
        ("scalex", "1"),
        ("scaley", "1"),
        ("fire", "null"),
        ("foregroundtex", "null"),
    ]);
    fields.extend(changes.iter().copied());
    let fields: Vec<_> = fields
        .into_iter()
        .map(|(key, value)| format!("\"{key}\": {value}"))
        .collect();
    format!("{{{}}}", fields.join(", "))
}

fn lump(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

#[test]
fn every_kind_of_sky_is_read() {
    let front = r#"{"name": "front", "mid": 90.5, "scrollx": -4,
        "scrolly": 2, "scalex": 0.5, "scaley": -1}"#;
    let fire = r#"{"palette": [0, 47, 191], "updatetime": 0.05}"#;
    let skies = [
        sky_with(&[("name", "\"CLOUDS\""), ("scalex", "2")]),
        sky_with(&[("type", "1"), ("fire", fire)]),
        sky_with(&[("type", "2"), ("foregroundtex", front)]),
    ];
    let (read, problems) = parse(&format!("\"skies\": [{}]", skies.join(",")));
    assert_eq!(problems, [""; 0]);
    let back = SkyLayer {
        texture: lump("SKY1"),
        mid: 100.0,
        scroll: [0.0; 2],
        scale: [1.0; 2],
    };
    let clouds =
        SkyLayer { texture: lump("CLOUDS"), scale: [2.0, 1.0], ..back };
    let front = SkyLayer {
        texture: lump("FRONT"),
        mid: 90.5,
        scroll: [-4.0, 2.0],
        scale: [0.5, -1.0],
    };
    let fire = SkyFire { palette: vec![0, 47, 191], update_seconds: 0.05 };
    let fire = SkyDefinition { back, kind: SkyKind::Fire(fire) };
    assert_eq!(
        read.skies,
        [
            SkyDefinition { back: clouds, kind: SkyKind::Plain },
            fire.clone(),
            SkyDefinition { back, kind: SkyKind::Foreground(front) },
        ]
    );
    // Of two skies with a texture the first counts.
    assert_eq!(read.sky(lump("SKY1")), Some(&fire));
    assert_eq!(read.sky(lump("SKY2")), None);
}

#[test]
fn flats_show_a_sky_but_the_flat_of_the_map_sky_stays() {
    let (read, problems) = parse(
        "\"skies\": null, \"flatmapping\": [\n\
         {\"flat\": \"F_ONE\", \"sky\": \"SKY1\"},\n\
         {\"flat\": \"F_SKY1\", \"sky\": \"SKY2\"},\n\
         {\"flat\": \"F_ONE\", \"sky\": \"SKY3\"},\n7]",
    );
    assert_eq!(read.flats, BTreeMap::from([(lump("F_ONE"), lump("SKY3"))]));
    assert_eq!(
        problems,
        [
            "line 6: `flatmapping` left out: `F_SKY1` always shows the map's \
             sky",
            "line 8: `flatmapping` left out: needs fields",
        ]
    );
}

#[test]
fn a_bad_sky_is_left_out_and_named_with_its_line() {
    let fire = |palette: &str, time: &str| {
        format!("{{\"palette\": {palette}, \"updatetime\": {time}}}")
    };
    let cold = fire("[]", "1");
    let bright = fire("[256]", "1");
    let still = fire("[1]", "0");
    for (changes, expected) in [
        (&[("type", "3")][..], "`type` needs to be 0, 1 or 2"),
        (&[("type", "1")], "`fire` is missing"),
        (&[("type", "2")], "`foregroundtex` is missing"),
        (&[("name", "7")], "`name` needs the name of a lump"),
        (&[("mid", "\"100\"")], "`mid` needs a number"),
        (&[("scrolly", "1e300")], "`scrolly` needs a number"),
        (&[("scalex", "0")], "`scalex` cannot be 0"),
        (
            &[("type", "1"), ("fire", &cold)],
            "`palette` needs a list of numbers from 0 to 255",
        ),
        (
            &[("type", "1"), ("fire", &bright)],
            "`palette` needs a list of numbers from 0 to 255",
        ),
        (
            &[("type", "1"), ("fire", &still)],
            "`updatetime` needs to be more than 0",
        ),
    ] {
        let (good, bad) = (sky_with(&[]), sky_with(changes));
        let (read, problems) = parse(&format!("\"skies\": [{good},\n{bad}]"));
        assert_eq!(read.skies.len(), 1, "{bad}");
        assert_eq!(problems, [format!("line 5: `skies` left out: {expected}")]);
    }
}

#[test]
fn what_does_not_belong_is_named_but_costs_nothing_else() {
    let front = r#"{"name": 7}"#;
    let sky = sky_with(&[("foregroundtex", front)]);
    let (read, problems) = parse(&format!(
        "\"skies\": [{sky}],\n\"flatmapping\": [],\n\"moons\": 2,\n\
         \"comment\": \"\""
    ));
    assert_eq!(read.skies.len(), 1);
    assert_eq!(
        problems,
        [
            "line 4: `skies` `foregroundtex` does not fit the `type`",
            "line 5: `flatmapping` needs a list",
            "line 6: `moons` is not supported",
        ]
    );
}

#[test]
fn the_last_lump_counts_and_the_game_knows_its_flats() {
    let lump_with = |flat: &str| {
        format!(
            "{{\"type\": \"skydefs\", \"version\": \"1.0.0\", \"data\": \
             {{\"flatmapping\": [{{\"flat\": \"{flat}\", \"sky\": \"S\"}}]}}}}"
        )
    };
    let mut store = ResourceStore::new();
    assert!(store.sky_definitions().flats.is_empty());
    for flat in ["F_OLD", "F_NEW"] {
        let text = lump_with(flat);
        let wad = crate::tests::wad(&[("SKYDEFS", text.as_bytes())]);
        store.mount_wad_bytes("sky.wad", wad).unwrap();
        assert!(store.sky_definitions().flats.contains_key(&lump(flat)));
    }
    let game = store.game_definitions();
    assert!(game.is_sky_flat(lump("F_NEW")));
    assert!(!game.is_sky_flat(lump("F_OLD")));
}
