use super::{DemoLoopPage, read};
use crate::tests::wad;
use crate::{LumpName, ResourceStore};

fn lump(entries: &str) -> String {
    format!(
        "{{\"type\": \"demoloop\", \"version\": \"1.0.0\",\n\
         \"metadata\": {{}}, \"data\": {{\"entries\": [\n{entries}\n]}}}}"
    )
}

fn entry(picture: &str, song: &str, rest: &str) -> String {
    format!(
        r#"{{"primarylump": "{picture}", "secondarylump": {song}, {rest}}}"#
    )
}

const MELTS: &str = r#""duration": 7.0, "type": 0, "outrowipe": 1"#;
const STILL: &str = r#""duration": 0.001, "type": 0, "outrowipe": 0"#;

#[test]
fn pages_have_songs_times_and_melts() {
    let text = lump(
        &[
            entry("TITLEPIC", "\"D_DM2TTL\"", MELTS),
            entry("DEMO1", "null", r#""type": 1, "outrowipe": 1"#),
            entry("CREDIT", "\"\"", STILL),
        ]
        .join(",\n"),
    );
    let (pages, problems) = read(text.as_bytes()).unwrap();
    assert_eq!(problems, [""; 0]);
    let name = |name| LumpName::parse(name).unwrap();
    assert_eq!(
        pages,
        [
            DemoLoopPage {
                picture: name("TITLEPIC"),
                song: Some(name("D_DM2TTL")),
                tics: 245,
                melts: true,
            },
            DemoLoopPage {
                picture: name("CREDIT"),
                song: None,
                tics: 1,
                melts: false,
            },
        ]
    );
}

#[test]
fn a_bad_page_is_left_out_with_its_line() {
    let text = lump(
        &[
            entry("TITLEPIC", "null", MELTS),
            entry("MUCH_TOO_LONG", "null", MELTS),
            entry("CREDIT", "7", MELTS),
            entry("CREDIT", "null", r#""type": 0, "outrowipe": 0"#),
            entry("CREDIT", "null", r#""duration": 1, "type": 0"#),
            entry("CREDIT", "null", r#""duration": 1, "type": 2"#),
            "7".to_owned(),
        ]
        .join(",\n"),
    );
    let (pages, problems) = read(text.as_bytes()).unwrap();
    assert_eq!(pages.len(), 1);
    let expected = [
        "4: a page is left out: `primarylump` needs the name of a lump",
        "5: a page is left out: `secondarylump` needs the name of a lump",
        "6: a page is left out: `duration` needs a number",
        "7: a page is left out: `outrowipe` needs to be 0 or 1",
        "8: a page is left out: `type` needs to be 0 or 1",
        "9: a page is left out: it needs fields",
    ]
    .map(|it| format!("line {it}"));
    assert_eq!(problems, expected);
    let (pages, problems) = read(lump("").as_bytes()).unwrap();
    assert!(pages.is_empty());
    assert_eq!(problems, ["line 2: `entries` needs a list"]);
}

#[test]
fn a_page_without_a_picture_never_shows() {
    let text = lump(
        &[entry("TITLEPIC", "null", MELTS), entry("NOTHING", "null", MELTS)]
            .join(",\n"),
    );
    let mut store = ResourceStore::new();
    let bytes = wad(&[("DEMOLOOP", text.as_bytes()), ("TITLEPIC", b"")]);
    store.mount_wad_bytes("title.wad", bytes).unwrap();
    let pages: Vec<_> =
        store.demo_loop().iter().map(|page| page.picture.as_str()).collect();
    assert_eq!(pages, ["TITLEPIC"]);
}
