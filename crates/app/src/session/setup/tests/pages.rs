//! The pages between maps that a WAD defines.

use redlink_engine::ExitKind;

use super::*;
use crate::screen::recording::Fixture;

fn page(background: &str, song: &str, condition: u8) -> String {
    format!(
        r#"{{"type": "interlevel", "version": "1.0.0", "data": {{
            "music": "{song}", "backgroundimage": "{background}",
            "layers": [{{"conditions": null, "anims": [{{
                "x": 100, "y": 80, "conditions": [
                    {{"condition": {condition}, "param": 1}}],
                "frames": [{{"image": "TORCH", "type": 1, "duration": 0,
                    "maxduration": 0}}]}}]}}]}}}}"#
    )
}

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut data, mut directory) = (Vec::new(), Vec::new());
    for (name, lump) in lumps {
        directory.extend((12 + data.len() as u32).to_le_bytes());
        directory.extend((lump.len() as u32).to_le_bytes());
        let mut encoded = [0; 8];
        encoded[..name.len()].copy_from_slice(name.as_bytes());
        directory.extend(encoded);
        data.extend(*lump);
    }
    let count = (lumps.len() as u32).to_le_bytes();
    let start = (12 + data.len() as u32).to_le_bytes();
    [b"PWAD", &count, &start, &*data, &*directory].concat()
}

/// A session on `MAP01`, whose exit leads to `MAP02`. The WAD's `UMAPINFO`
/// gives them these keys.
fn session(first: &str, second: &str, fixture: &Fixture) -> Session {
    let maps = format!(
        "map MAP01 {{ next = \"MAP02\" {first} }} map MAP02 {{ {second} }}"
    );
    let left = page("LEFT", "D_LEFT", 6);
    let ahead = page("AHEAD", "D_AHEAD", 3);
    let bytes = wad(&[
        ("UMAPINFO", maps.as_bytes()),
        ("LEFTPAGE", left.as_bytes()),
        ("NEXTPAGE", ahead.as_bytes()),
        ("BROKEN", b"{}"),
        ("RED", &[[200, 0, 0]; 256].concat()),
        ("SHORT", b"-"),
        ("COLORMAP", &[0; 34 * 256]),
        ("LEFT", b"-"),
        ("AHEAD", b"-"),
        ("TORCH", b"-"),
        ("D_DM2INT", b"-"),
        ("D_LEFT", b"-"),
        ("D_AHEAD", b"-"),
        ("MAP02", b""),
        ("THINGS", b""),
        ("LINEDEFS", b""),
        ("SIDEDEFS", b""),
        ("VERTEXES", b""),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", b""),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("pages.wad", bytes).unwrap();
    let level = RuntimeLevel::start(
        &square_map(),
        CompatibilityProfile::DEFAULT,
        resources.game_definitions(),
        &|_| None,
        &[],
        LevelOptions::default(),
        None,
    )
    .unwrap();
    let body = PlayerBody::spawn(&level).unwrap();
    let world = Box::new(World::new(level, body));
    let mut setup = SessionSetup::empty();
    setup.runtime = Some(RuntimeController::new(world, false).unwrap());
    setup.resources = Some(Arc::new(resources));
    setup.map_name = LumpName::parse("MAP01").ok();
    setup.edition = Some("doom2");
    setup.map_naming_scheme = Some(MapNamingScheme::Numbered);
    setup.ui.screen_pictures = Some(fixture.pictures.clone());
    let mut session = setup.into_session();
    session.start_campaign(ExitKind::Normal);
    session
}

/// The first two things drawn on the tallies and on the page that names the
/// next map.
fn drawn(first: &str, second: &str) -> [String; 2] {
    let names = ["INTERPIC", "STILL", "LEFT", "AHEAD", "TORCH", "WIF"];
    let fixture = Fixture::new(names.map(str::to_owned));
    let mut session = session(first, second, &fixture);
    let draw = |session: &mut Session| {
        let SessionState::Intermission(state) = &mut session.state else {
            panic!("no intermission")
        };
        let mut sprites = Vec::new();
        state.ui.append_sprites(&mut sprites);
        let mut text = String::new();
        fixture.write(&mut text, "", &sprites);
        let names = text.lines().skip(1).filter_map(|it| it.split(' ').next());
        names.take(2).collect::<Vec<_>>().join(" ")
    };
    let tallies = draw(&mut session);
    for _ in 0..2 {
        session.advance_intermission(true, 1.0 / 35.0);
    }
    [tallies, draw(&mut session)]
}

#[test]
fn an_animated_page_goes_before_a_picture() {
    let still = "exitpic = \"STILL\"";
    let [tallies, next] = drawn(still, "");
    assert!(tallies.starts_with("STILL ") && next.starts_with("STILL "));

    let first = format!("{still} exitanim = \"LEFTPAGE\"");
    let second = "enterpic = \"STILL\" enteranim = \"NEXTPAGE\"";
    assert_eq!(drawn(&first, second), ["LEFT TORCH", "AHEAD TORCH"]);
    // Each counts for its own page only.
    let [tallies, next] = drawn(&first, "");
    assert_eq!(tallies, "LEFT TORCH");
    assert!(next.starts_with("STILL "), "{next}");
}

#[test]
fn an_animated_page_has_a_song_of_its_own() {
    let songs = |first: &str, second: &str| {
        let pictures = ["LEFT", "AHEAD", "TORCH"].map(str::to_owned);
        let mut session = session(first, second, &Fixture::new(pictures));
        let song = |session: &Session| {
            let selection = session.selected_music(false).unwrap();
            assert!(selection.looping);
            selection.store.info(selection.id).unwrap().name.to_string()
        };
        let tallies = song(&session);
        for _ in 0..2 {
            session.advance_intermission(true, 1.0 / 35.0);
        }
        [tallies, song(&session)]
    };
    assert_eq!(songs("", ""), ["D_DM2INT", "D_DM2INT"]);
    let [left, next] = ["exitanim = \"LEFTPAGE\"", "enteranim = \"NEXTPAGE\""];
    assert_eq!(songs(left, next), ["D_LEFT", "D_AHEAD"]);
    assert_eq!(songs(left, ""), ["D_LEFT", "D_DM2INT"]);
}

#[test]
fn a_broken_page_gives_way_to_the_originals_not_to_a_picture() {
    let keys = "exitpic = \"STILL\" exitanim = \"BROKEN\"";
    let [tallies, _] = drawn(keys, "");
    assert!(tallies.starts_with("INTERPIC "), "{tallies}");
}

#[test]
fn an_ending_can_have_a_palette_of_its_own() {
    let reds = |ending: &str| {
        let fixture = Fixture::new(["STILL"].map(str::to_owned));
        let mut session = session(ending, "", &fixture);
        let mut reds = Vec::new();
        for _ in 0..3 {
            let SessionState::Intermission(state) = &session.state else {
                panic!("no intermission")
            };
            let palette = state.ending_palette();
            reds.push(palette.map(|it| it.plain[..3].to_vec()));
            // A story takes a press only after a delay.
            for tic in 0..54 {
                session.advance_intermission(tic >= 52, 1.0 / 35.0);
            }
        }
        reds
    };
    let red = Some(vec![200, 0, 0]);
    let picture = "endpic = \"STILL\" intertext = \"Done.\"";
    let with =
        |ending: &str, name| reds(&format!("{ending} endpalette = \"{name}\""));
    // The tallies and the story before it keep the colors of the game.
    assert_eq!(with(picture, "RED"), [None, None, red.clone()]);
    assert_eq!(reds(picture), [None, None, None]);
    assert_eq!(with("endbunny = true", "RED")[1], red);
    assert_eq!(with("endcast = true", "RED"), [None, None, None]);
    for broken in ["SHORT", "NOWHERE"] {
        assert_eq!(with(picture, broken), [None, None, None], "{broken}");
    }
}
