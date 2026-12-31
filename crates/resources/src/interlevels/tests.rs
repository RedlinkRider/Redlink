use redlink_definitions::{
    InterlevelAnimation, InterlevelCondition as Condition,
    InterlevelDefinition, InterlevelDuration as Duration, InterlevelFrame,
};

use super::read;
use crate::tests::wad;
use crate::{LumpName, ResourceStore};

const FRAME: &str = r#"{"image": "TORCH", "type": 1, "duration": 0}"#;

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

fn text(fields: &str) -> String {
    format!(
        "{{\"type\": \"interlevel\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}}, \"data\": {{\n{fields}\n}}}}"
    )
}

/// Reads a lump where every picture but `GONE` is there.
fn lump(fields: &str) -> (Option<InterlevelDefinition>, Vec<String>) {
    let has_picture = |picture| picture != name("GONE");
    read(text(fields).as_bytes(), &has_picture).unwrap()
}

/// The page with one layer, whose list of animations starts on line 5.
fn animations(list: &str) -> (Vec<InterlevelAnimation>, Vec<String>) {
    let (page, problems) = lump(&format!(
        "\"music\": \"SONG\", \"backgroundimage\": \"BACK\",\n\
         \"layers\": [{{\"conditions\": null, \"anims\": [\n{list}]}}]"
    ));
    let layers = page.unwrap().layers.into_iter();
    (layers.flat_map(|it| it.animations).collect(), problems)
}

#[test]
fn a_page_has_a_song_a_background_and_layers() {
    let (page, problems) = lump(&format!(
        r#""music": "SONG", "backgroundimage": "BACK", "layers": [
            {{"anims": [{{"x": 10, "y": -2, "frames": [{FRAME}],
                "conditions": null}}],
              "conditions": [{{"condition": 6, "param": 0}}]}}]"#
    ));
    assert_eq!(problems, [""; 0]);
    let page = page.unwrap();
    assert_eq!((page.music, page.background), (name("SONG"), name("BACK")));
    assert_eq!(
        page.pictures().collect::<Vec<_>>(),
        [name("BACK"), name("TORCH")]
    );
    let [layer] = &page.layers[..] else { panic!("not one layer") };
    assert_eq!(layer.conditions, [Condition::Tallies]);
    let [animation] = &layer.animations[..] else { panic!("not one") };
    assert_eq!(animation.position, [10, -2]);
    assert!(animation.conditions.is_empty());

    // Nothing needs to lie over the background.
    let bare = r#""music": "SONG", "backgroundimage": "BACK", "layers": null"#;
    let (page, problems) = lump(bare);
    assert_eq!(problems, [""; 0]);
    assert!(page.unwrap().layers.is_empty());
}

#[test]
fn a_frame_lasts_for_ever_a_fixed_time_or_a_random_one() {
    let frame = |fields: &str| {
        let list = format!(
            r#"{{"x": 0, "y": 0, "frames": [{{"image": "TORCH", {fields}}}]}}"#
        );
        let (mut animations, problems) = animations(&list);
        (animations.pop().map(|it| it.frames[0]), problems)
    };
    let sound = |duration, random_start| {
        let picture = name("TORCH");
        let frame = InterlevelFrame { picture, duration, random_start };
        (Some(frame), Vec::new())
    };
    let endless = r#""type": 1, "duration": 0, "maxduration": 0"#;
    assert_eq!(frame(endless), sound(Duration::Endless, false));
    let fixed = r#""type": 4098, "duration": 2"#;
    assert_eq!(frame(fixed), sound(Duration::Fixed(70), true));
    // Even the shortest time is one tic.
    let short = r#""type": 2, "duration": 0.001"#;
    assert_eq!(frame(short), sound(Duration::Fixed(1), false));
    let random = r#""type": 4, "duration": 1, "maxduration": 3"#;
    let duration = Duration::Random { least: 35, most: 105 };
    assert_eq!(frame(random), sound(duration, false));

    let one_bit = "`type` needs one of 1, 2 and 4";
    for (fields, problem) in [
        (r#""duration": 1"#, one_bit),
        (r#""type": 3, "duration": 1"#, one_bit),
        (r#""type": 2"#, "`duration` needs a number"),
        (r#""type": 2, "duration": 0"#, "`duration` needs to be above 0"),
        (r#""type": 4, "duration": 1"#, "`maxduration` needs a number"),
        (
            r#""type": 4, "duration": 2, "maxduration": 1"#,
            "`maxduration` is below `duration`",
        ),
    ] {
        let expected = [
            format!("line 5: an item is left out: {problem}"),
            "line 5: an animation is left out: it needs all its `frames`"
                .to_owned(),
            "line 4: a layer is left out: it has no animation".to_owned(),
        ];
        assert_eq!(frame(fields), (None, expected.to_vec()));
    }
}

#[test]
fn every_condition_is_read() {
    let conditions = |list: &str| {
        let (mut animations, problems) = animations(&format!(
            r#"{{"x": 0, "y": 0, "frames": [{FRAME}], "conditions": {list}}}"#
        ));
        (animations.pop().map(|it| it.conditions), problems)
    };
    let all: Vec<_> = (0..=7)
        .map(|it| format!(r#"{{"condition": {it}, "param": 3}}"#))
        .collect();
    let (read, problems) = conditions(&format!("[{}]", all.join(", ")));
    assert_eq!(problems, [""; 0]);
    let expected = vec![
        Condition::MapAbove(3),
        Condition::MapIs(3),
        Condition::Visited(3),
        Condition::NotSecret,
        Condition::SecretVisited,
        Condition::Tallies,
        Condition::Entering,
    ];
    assert_eq!(read, Some(expected));
    assert_eq!(conditions("[]"), (Some(Vec::new()), Vec::new()));

    // Without one of them the animation could show when it must not.
    let (read, problems) =
        conditions(r#"[{"condition": 6}, {"condition": 8}]"#);
    assert_eq!(read, None);
    let expected = [
        "line 5: an item is left out: `condition` needs to be from 0 to 7",
        "line 5: an animation is left out: it needs all its `conditions`",
        "line 4: a layer is left out: it has no animation",
    ];
    assert_eq!(problems, expected);
}

#[test]
fn a_bad_animation_leaves_the_others() {
    let (animations, problems) = animations(&format!(
        "{{\"x\": 1, \"y\": 1, \"frames\": [{FRAME}], \"flip\": true}},\n\
         {{\"x\": 2, \"y\": 2, \"frames\": [{{\"image\": \"GONE\",\n\
         \"type\": 1}}]}},\n\
         {{\"x\": 3, \"y\": 3, \"frames\": []}},\n\
         {{\"x\": 4, \"y\": 4, \"frames\": [{FRAME}], \"flip\": true}}"
    ));
    let places: Vec<_> = animations.iter().map(|it| it.position[0]).collect();
    assert_eq!(places, [1, 4]);
    let expected = [
        "line 5: `flip` is not supported",
        "line 6: an item is left out: there is no picture GONE",
        "line 6: an animation is left out: it needs all its `frames`",
        "line 8: an animation is left out: it has no frame",
    ];
    assert_eq!(problems, expected);
}

#[test]
fn a_page_needs_its_background_and_song() {
    for (fields, problem) in [
        (r#""music": "SONG""#, "`backgroundimage` needs the name of a lump"),
        (
            r#""music": "SONG", "backgroundimage": "GONE""#,
            "there is no picture GONE",
        ),
        (r#""backgroundimage": "BACK""#, "`music` needs the name of a lump"),
    ] {
        let (page, problems) = lump(fields);
        assert_eq!(page, None);
        assert_eq!(
            problems,
            [format!("line 2: the page is left out: {problem}")]
        );
    }
}

#[test]
fn the_store_has_the_pages_that_maps_name() {
    let page =
        text(r#""music": "SONG", "backgroundimage": "BACK", "layers": null"#);
    let maps = r#"map MAP01 { exitanim = "LEFT" enteranim = "BROKEN" }"#;
    let bytes = wad(&[
        ("UMAPINFO", maps.as_bytes()),
        ("BACK", b""),
        ("LEFT", page.as_bytes()),
        ("BROKEN", b"{}"),
        ("OTHER", page.as_bytes()),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("pages.wad", bytes).unwrap();
    let found = |it| store.interlevel(name(it)).is_some();
    assert!(found("LEFT"));
    assert!(!found("BROKEN") && !found("OTHER"));
}
