//! Items that say what they give by ID24's fields.

use std::ops::ControlFlow;

use redlink_definitions::actors::Id24Flags;
use redlink_definitions::{
    ActorDefinition, GameDefinitions, GameMessage, ItemPickup, SoundEffect,
    SoundId,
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
fn an_item_gives_everything_its_fields_say() {
    let mut room = Room::new(CLIP, |clip| {
        clip.pickup = ItemPickup {
            // A box of shells, the chaingun and the red skull.
            ammo: Some(1),
            ammo_category: Some(1),
            weapon: Some(3),
            item: Some(6),
            flash: 40,
            sound: SoundId(1),
            message: Some("USER_FOUND"),
        };
    });
    assert_eq!(room.touch(), ["Found it!"]);
    let inventory = room.body.inventory();
    assert_eq!(inventory.ammo(AmmoType::Shells), 20);
    // Those of the chaingun, but none for the clip that it still shows.
    assert_eq!(inventory.ammo(AmmoType::Bullets), 50 + 20);
    assert!(inventory.owns_weapon(WeaponType::Chaingun));
    assert!(room.body.keys.has(KeyColor::Red, KeyItem::Skull));
    assert_eq!(room.body.bonus_count, 40);
    assert_eq!(room.sounds(), [SoundEffect::Monster("DSPISTOL")]);
    assert!(room.level.thing_collected(room.item));
}

#[test]
fn the_category_says_how_much_ammunition_there_is() {
    let cells = |category| {
        let mut room = Room::new(CLIP, |clip| {
            clip.pickup.ammo = Some(2);
            clip.pickup.ammo_category = category;
        });
        room.touch();
        (room.body.inventory().ammo(AmmoType::Cells), room.sounds().len())
    };
    // A clip, a box, a weapon and a backpack hold 20, 100, 40 and 20.
    let found = [0, 1, 2, 3].map(|it| cells(Some(it)).0);
    assert_eq!(found, [20, 100, 40, 20]);
    assert_eq!(cells(Some(1 | ItemPickup::DROPPED)).0, 50);
    assert_eq!(cells(Some(2 | 8)).0, 100);
    // Without one the item gives nothing and stays.
    assert_eq!(cells(None), (0, 0));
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
fn an_item_can_give_only_a_message() {
    let mut room = Room::new(CLIP, |clip| {
        clip.pickup.item = Some(0);
        clip.pickup.message = Some("USER_FOUND");
    });
    let before = room.body.inventory();
    assert_eq!(room.touch(), ["Found it!"]);
    assert_eq!(room.body.inventory(), before);
    assert_eq!(room.sounds(), [SoundEffect::ItemPickup]);
    assert!(room.level.thing_collected(room.item));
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

#[test]
fn the_new_weapons_and_their_fuel_can_be_picked_up() {
    const FUEL_TANK: u16 = 0x9033;
    const CALAMITY_BLADE: u16 = 0x9034;
    const INCINERATOR: u16 = 0x9035;
    for (number, fuel, weapon) in [
        (FUEL_TANK, 50, None),
        (CALAMITY_BLADE, 20, Some(WeaponType::CalamityBlade)),
        (INCINERATOR, 20, Some(WeaponType::Incinerator)),
    ] {
        let mut room = Room::new(number, |_| {});
        assert_eq!(room.touch().len(), 1, "{number:x}");
        let inventory = room.body.inventory();
        assert_eq!(inventory.ammo(AmmoType::Fuel), fuel);
        assert_eq!(inventory.pending_weapon(), weapon);
        assert!(weapon.is_none_or(|it| inventory.owns_weapon(it)));
    }
}
