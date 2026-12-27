use redlink_definitions::{GameDefinitions, SoundEffect};

use super::*;

#[test]
fn the_bunny_scroll_fires_a_pistol_for_each_end_letter_after_the_first() {
    let mut finale = Finale::new(
        GameDefinitions::builtin(),
        BUNNY_MAP,
        MapNamingScheme::Episodes,
        GameMission::Doom,
        false,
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
        false,
    );
    assert_eq!(finale.text, "all is well.");
    let Some(Stage::Cast(cast)) = finale.after_text else { panic!() };
    assert_eq!(cast.name(), "a clerk");
}
