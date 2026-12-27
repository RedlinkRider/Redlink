use super::*;
use crate::CompatibilityStandard::{Boom, Vanilla};
use crate::{SoundId, SpriteId, StateId};

#[test]
fn an_older_game_lacks_nothing_its_own_content_refers_to() {
    for standard in [Vanilla, Boom] {
        let game = GameDefinitions::builtin_for(standard);
        for state in game.states() {
            assert!(game.sprite(state.sprite).is_some(), "{state:?}");
            assert!(game.state(state.next).is_some(), "{state:?}");
            let known = |it: crate::actors::ActionFunction| {
                standard.includes(it.introduced_by())
            };
            assert!(state.action.is_none_or(known), "{state:?}");
        }
        for thing in &game.things {
            let first = thing.states;
            let sounds = thing.sounds;
            let states = [
                first.spawn,
                first.see,
                first.melee,
                first.missile,
                first.pain,
                first.death,
                first.xdeath,
                first.raise,
            ];
            assert!(states.iter().all(|&it| game.state(it).is_some()));
            let sounds = [
                sounds.see,
                sounds.attack,
                sounds.pain,
                sounds.death,
                sounds.active,
            ];
            let known = |it| it == SoundId(0) || game.sound_lump(it).is_some();
            assert!(sounds.into_iter().all(known), "{:?}", thing.class);
            assert!(!thing.flags.bounces && !thing.flags.touchy);
        }
    }
}

#[test]
fn each_game_ends_with_the_last_rows_of_its_own() {
    let doom = GameDefinitions::builtin_for(Vanilla);
    let boom = GameDefinitions::builtin_for(Boom);
    let all = GameDefinitions::builtin();
    let sprites = |game: &GameDefinitions| {
        [137, 138, 139].map(|it| game.sprite(SpriteId(it)).is_some())
    };
    assert_eq!(sprites(&doom), [true, false, false]);
    assert_eq!(sprites(&boom), [true, true, false]);
    assert_eq!(all.sprite(SpriteId(138)), Some("TNT1"));
    assert_eq!(all.sprite(SpriteId(139)), Some("DOGS"));
    assert_eq!(doom.sound_lump(SoundId(108)), Some("DSRADIO"));
    assert_eq!(doom.sound_lump(SoundId(109)), None);
    assert!(boom.state(StateId(967)).is_some());
    assert!(boom.state(StateId(968)).is_none());
    assert!(boom.thing(139).is_some() && boom.thing(140).is_none());
    assert!(doom.thing(137).is_some() && doom.thing(138).is_none());
}

#[test]
fn maps_hold_only_the_things_of_their_game() {
    let newer = |game: &GameDefinitions| {
        [888, 2016, 2017, 5001, 5002].map(|it| game.map_thing(it).is_some())
    };
    let doom = GameDefinitions::builtin_for(Vanilla);
    assert_eq!(newer(&doom), [false; 5]);
    let boom = GameDefinitions::builtin_for(Boom);
    assert_eq!(newer(&boom), [false, false, false, true, true]);
    assert_eq!(newer(GameDefinitions::builtin()), [true; 5]);
}
