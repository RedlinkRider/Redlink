use redlink_definitions::{
    BunnyScrollDefinition, CastEntry, CastFrame, FinaleDefinition, FinaleKind,
    GameDefinitions, LumpName, MapEntry, Setting, SoundEffect, SoundId,
};

use super::*;

/// The way out of a game's last map.
fn last_map() -> MapExitRoute {
    MapExitRoute {
        destination: None,
        finale_before_destination: true,
        secret_exit: false,
        ending: Some(Ending::CastCall),
        shows_tallies: true,
        shows_next_map: true,
    }
}

#[test]
fn the_bunny_scroll_fires_a_pistol_for_each_end_letter_after_the_first() {
    let mut finale = Finale::new(
        GameDefinitions::builtin(),
        "E3M8",
        MapNamingScheme::Episodes,
        GameMission::Doom,
        &last_map(),
    );
    finale.stage = Stage::BunnyScroll;
    finale.stage_tics = 0;
    let shots: Vec<u32> = (0..1400)
        .filter_map(|_| {
            let (_, sound) = finale.tic(false);
            sound.map(|sound| {
                assert_eq!(sound, SoundEffect::Pistol);
                finale.stage_tics
            })
        })
        .collect();
    assert_eq!(shots, [1185, 1190, 1195, 1200, 1205, 1210]);
}

#[test]
fn a_patch_changes_the_story_and_the_names_of_the_cast() {
    let mut game = GameDefinitions::builtin().clone();
    game.replace_string("C4TEXT", "all is well.");
    game.replace_string("CC_ZOMBIE", "a clerk");
    let game = Box::leak(Box::new(game));
    let finale = Finale::new(
        game,
        CAST_MAP,
        MapNamingScheme::Numbered,
        GameMission::DoomII,
        &last_map(),
    );
    assert_eq!(finale.text, "all is well.");
    let Some(Stage::Cast(cast)) = finale.after_text else { panic!() };
    assert_eq!(cast.name(), "a clerk");
}

#[test]
fn a_map_entry_tells_its_own_story_or_none() {
    let map = LumpName::parse("MAP30").unwrap();
    let finale = |story, secret_exit| {
        let mut game = GameDefinitions::builtin().clone();
        let entry = MapEntry { story, ..MapEntry::default() };
        game.replace_map_entry(map, entry);
        let route = MapExitRoute { secret_exit, ..last_map() };
        Finale::new(
            Box::leak(Box::new(game)),
            CAST_MAP,
            MapNamingScheme::Numbered,
            GameMission::DoomII,
            &route,
        )
    };
    let own = || Some(Setting::Given("All is well.".to_owned()));
    assert_eq!(finale(own(), false).text, "All is well.");
    let original = GameMission::DoomII.string("C4TEXT").unwrap();
    assert_eq!(finale(own(), true).text, original);
    assert_eq!(finale(None, false).text, original);
    // The cast walks in at once.
    let cleared = finale(Some(Setting::Cleared), false);
    assert!(matches!(cleared.stage, Stage::Cast(_)));
}

/// A finale after `MAP30` that a WAD defines, with a map to go on to or none.
fn own(kind: FinaleKind, next: Option<&str>) -> Finale {
    let mut game = GameDefinitions::builtin().clone();
    let story = Some(Setting::Cleared);
    let entry = MapEntry { story, ..MapEntry::default() };
    game.replace_map_entry(LumpName::parse("MAP30").unwrap(), entry);
    game.replace_string("USER_CC_CLERK", "a clerk");
    let definition = FinaleDefinition {
        background: LumpName::parse("CREDIT").unwrap(),
        music: LumpName::parse("D_VICTOR").unwrap(),
        music_loops: true,
        goes_on: next.is_some(),
        kind,
    };
    let route = MapExitRoute {
        destination: next.map(|next| LumpName::parse(next).unwrap()),
        ending: Some(Ending::Own(Box::leak(Box::new(definition)))),
        ..last_map()
    };
    Finale::new(
        Box::leak(Box::new(game)),
        CAST_MAP,
        MapNamingScheme::Numbered,
        GameMission::DoomII,
        &route,
    )
}

fn cast_frame(picture: &str, tics: u32, sound: u32) -> CastFrame {
    CastFrame {
        picture: LumpName::parse(picture).unwrap(),
        mirrored: false,
        tics,
        sound: (sound > 0).then_some(SoundId(sound)),
        translation: None,
        transparency: None,
    }
}

/// Two members: a clerk that says 36, walks and dies with 59, and one that
/// is silent and vanishes.
fn two_members() -> FinaleKind {
    FinaleKind::CastCall(vec![
        CastEntry {
            name: "USER_CC_CLERK".to_owned(),
            alert_sound: Some(SoundId(36)),
            alive: vec![cast_frame("A1", 2, 0), cast_frame("A2", 1, 1)],
            death: vec![cast_frame("D1", 1, 0), cast_frame("D2", 2, 59)],
        },
        CastEntry {
            name: "NOBODY".to_owned(),
            alert_sound: None,
            alive: vec![cast_frame("B1", 9, 0)],
            death: Vec::new(),
        },
    ])
}

/// What each tic shows, `!` behind it if there is a sound.
fn cast_tics(finale: &mut Finale, presses: &[bool]) -> Vec<String> {
    let mut shown = Vec::new();
    for &press in presses {
        let (_, sound) = finale.tic(press);
        let FinalePage::OwnCast(name, frame) = finale.page() else {
            panic!("no cast")
        };
        let mark = if sound.is_some() { "!" } else { "" };
        shown.push(format!("{name} {}{mark}", frame.picture));
    }
    shown
}

#[test]
fn a_wads_own_cast_walks_until_a_press_kills_each_member() {
    let mut finale = own(two_members(), None);
    // A second press does not kill the dying.
    let mut presses = [false; 10];
    (presses[4], presses[5], presses[9]) = (true, true, true);
    assert_eq!(
        cast_tics(&mut finale, &presses),
        [
            "a clerk A1!",
            "a clerk A1",
            "a clerk A2!",
            "a clerk A1",
            "a clerk D1",
            "a clerk D2!",
            "a clerk D2",
            "NOBODY B1",
            "NOBODY B1",
            // It has no frames to die in, and the call starts over.
            "a clerk A1!",
        ]
    );
    assert!(!finale.over());
}

#[test]
fn the_next_map_follows_once_the_last_member_has_died() {
    let mut finale = own(two_members(), Some("MAP31"));
    let mut presses = [false; 7];
    (presses[1], presses[6]) = (true, true);
    cast_tics(&mut finale, &presses[..6]);
    assert!(!finale.over());
    cast_tics(&mut finale, &presses[6..]);
    assert!(finale.over());
}

#[test]
fn a_press_leaves_a_picture_only_if_a_map_follows() {
    for (next, over) in [(None, false), (Some("MAP31"), true)] {
        let mut finale = own(FinaleKind::Picture, next);
        finale.tic(false);
        assert!(matches!(finale.page(), FinalePage::Art) && !finale.over());
        finale.tic(true);
        assert_eq!(finale.over(), over);
    }
}

#[test]
fn a_wads_own_bunny_closes_with_its_own_pictures_and_sound() {
    let picture = |name| LumpName::parse(name).unwrap();
    let bunny = BunnyScrollDefinition {
        other_picture: picture("PFUB2"),
        closing_pictures: ["BYE0", "BYE1", "BYE2"].map(picture).to_vec(),
        sound: Some(SoundId(82)),
        position: [0, 0],
    };
    let mut finale = own(FinaleKind::BunnyScroll(bunny), None);
    let sounds: Vec<_> = (0..1400)
        .filter_map(|_| Some((finale.tic(false).1?, finale.stage_tics)))
        .collect();
    let sound = GameDefinitions::builtin().sound(SoundId(82)).unwrap();
    assert_eq!(sounds, [(sound, 1185), (sound, 1190)]);
}
