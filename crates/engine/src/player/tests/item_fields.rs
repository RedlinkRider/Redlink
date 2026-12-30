//! What ID24's fields change about items.

use std::ops::ControlFlow;

use redlink_definitions::actors::Id24Flags;
use redlink_definitions::{
    ActorDefinition, GameDefinitions, GameMessage, SoundEffect,
};

use super::*;
use crate::specials::{KeyColor, KeyItem};

/// The editor numbers of a clip and a blue card.
const CLIP: u16 = 2007;
const BLUE_CARD: u16 = 5;

/// The player, on a changed item of this editor number.
struct Room {
    level: RuntimeLevel,
    body: PlayerBody,
    item: crate::RuntimeThingId,
}

impl Room {
    fn new(
        editor_number: u16,
        change: impl FnOnce(&mut ActorDefinition),
    ) -> Self {
        let mut game = GameDefinitions::with_id24().clone();
        let mut thing = *game.map_thing(editor_number).unwrap();
        change(&mut thing);
        game.replace_thing(thing.class.thing_number().unwrap(), thing);
        game.replace_string("USER_FOUND", "Found it!");
        let mut level = level(&[]);
        level.set_test_definitions(Box::leak(Box::new(game)));
        let item = if editor_number == BLUE_CARD {
            level.set_test_key(p(8., 0.), editor_number)
        } else {
            level.add_test_thing(p(8., 0.), 0., editor_number, 0)
        };
        let body = PlayerBody::spawn(&level).unwrap();
        Self { level, body, item }
    }

    /// What the messages say that one tic on the item brings.
    fn touch(&mut self) -> Vec<String> {
        let messages =
            self.body.tic_with_items(&mut self.level, None, |_, _, _| {
                ControlFlow::Continue(())
            });
        let game = self.level.definitions();
        messages.iter().map(|it| it.text(game).into_owned()).collect()
    }

    fn sounds(&mut self) -> Vec<SoundEffect> {
        self.level.take_sound_events().map(|it| it.effect).collect()
    }
}

#[test]
fn a_message_of_its_own_does_not_change_what_an_item_gives() {
    let mut clip = Room::new(CLIP, |clip| {
        clip.pickup.message = Some("USER_FOUND");
    });
    assert_eq!(clip.touch(), ["Found it!"]);
    assert_eq!(clip.body.inventory().ammo(AmmoType::Bullets), 60);
    let mut card = Room::new(BLUE_CARD, |card| {
        card.pickup.message = Some("USER_FOUND");
    });
    assert_eq!(card.touch(), ["Found it!"]);
    assert!(card.body.keys.has(KeyColor::Blue, KeyItem::Card));
    // One that no string has is left out.
    let mut clip = Room::new(CLIP, |clip| {
        clip.pickup.message = Some("USER_LOST");
    });
    let usual = GameMessage::Clip.text(GameDefinitions::builtin());
    assert_eq!(clip.touch(), [usual]);
}

#[test]
fn a_weapon_or_key_that_stays_is_taken_once() {
    const SHOTGUN: u16 = 2001;
    for number in [SHOTGUN, BLUE_CARD] {
        let mut room = Room::new(number, |item| {
            item.flags.id24 = Id24Flags::from_bits(2);
        });
        assert_eq!(room.touch().len(), 1, "{number}");
        assert_eq!(room.touch().len(), 0, "{number}");
        assert_eq!(room.sounds().len(), 1, "{number}");
        assert!(!room.level.thing_collected(room.item));
    }
    // In deathmatch alone it does not stay here.
    let mut room = Room::new(SHOTGUN, |item| {
        item.flags.id24 = Id24Flags::from_bits(8);
    });
    room.touch();
    assert!(room.level.thing_collected(room.item));
}
