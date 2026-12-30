use super::*;
use crate::CompatibilityStandard::{Boom, Id24, Mbf, Vanilla};
use crate::SoundId;

#[test]
fn an_older_game_lacks_nothing_its_own_content_refers_to() {
    for standard in [Vanilla, Boom, Mbf, Id24] {
        let game = GameDefinitions::builtin_for(standard);
        for state in game.states() {
            assert!(game.sprite(state.sprite).is_some(), "{state:?}");
            assert!(game.state(state.next).is_some(), "{state:?}");
            let known = |it: crate::actors::ActionFunction| {
                standard.includes(it.introduced_by())
            };
            assert!(state.action.is_none_or(known), "{state:?}");
        }
        for (_, thing) in game.things.iter() {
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
            let has_mbf_flags = thing.flags.bounces || thing.flags.touchy;
            assert!(standard.includes(Mbf) || !has_mbf_flags);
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

#[test]
fn states_that_only_others_name_are_added() {
    let mut game = GameDefinitions::builtin().clone();
    let state = game.state_or_new(StateId(3_000)).unwrap();
    let next = StateId(4_000);
    game.replace_state(StateId(3_000), State { next, ..state });
    let mut thing = game.thing_or_new(200).unwrap();
    (thing.states.spawn, thing.editor_number) = (StateId(3_000), Some(20_000));
    game.replace_thing(200, thing);
    assert!(game.state(next).is_none());
    game.add_missing_states();
    assert_eq!(game.state(next).map(|it| it.next), Some(next));
    let row = game.following_states([StateId(3_000)]);
    assert_eq!(row, [StateId(3_000), next]);
    let class = ActorClass::Thing(200);
    assert_eq!(game.map_thing(20_000).map(|it| it.class), Some(class));

    let mut mbf = GameDefinitions::builtin_for(Mbf);
    assert!(mbf.sprite(SpriteId(145)).is_none());
    mbf.replace_thing(200, thing);
    assert!(mbf.thing(200).is_none() && mbf.thing(144).is_some());
}
