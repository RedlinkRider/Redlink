use redlink_definitions::{
    GameDefinitions, LumpName, MapEntry, Setting, SoundEffect,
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
