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
