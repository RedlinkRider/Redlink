use redlink_engine::PlayerBody;
use redlink_resources::{LumpName, ResourceStore};
use redlink_ui::{StatusBarCount, StatusBarPower, StatusBarValues};

use super::super::recorded::level;
use super::{FoundCounts, MapFacts, numbers, status_bar_values};

fn values(change: impl FnOnce(&mut PlayerBody)) -> StatusBarValues {
    let level = level();
    let mut player = PlayerBody::spawn(&level).unwrap();
    change(&mut player);
    let map = LumpName::parse("MAP01").unwrap();
    let mut found = FoundCounts::default();
    found.count(&level, 7);
    status_bar_values(
        &level,
        &player,
        MapFacts::new(&ResourceStore::new(), map),
        found,
        false,
    )
}

#[test]
fn a_new_player_has_fists_and_a_pistol() {
    let values = values(|_| {});
    assert_eq!((values.health, values.armor, values.full_armor), (100, 0, 100));
    let owned = values.weapons.iter().filter(|it| it.owned);
    assert_eq!(owned.map(|it| it.number).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(values.ready_weapon, 1);
    let [bullets, ..] = values.ammo[..] else { panic!("no ammunition") };
    assert_eq!((bullets.held, bullets.most), (50, 200));
    // The chainsaw shares the slot of the fists, and needs nothing.
    let saw = values.weapons[7];
    assert_eq!((saw.slot, saw.ammo), (1, None));
    assert_eq!(values.items, 0);
    assert_eq!(values.powers, [StatusBarPower::default(); 6]);
    assert_eq!(values.kills, StatusBarCount { found: 0, all: 0 });
}

#[test]
fn everything_the_player_holds_is_an_item() {
    let values = values(|player| player.give_all_weapons(true));
    let held: Vec<_> =
        (0..32).filter(|bit| values.items >> bit & 1 == 1).collect();
    // All six keys and blue armor.
    assert_eq!(held, [1, 2, 3, 4, 5, 6, 15]);
    assert_eq!(values.full_armor, 200);
}

#[test]
fn the_game_and_the_map_have_numbers() {
    assert_eq!(numbers("E3M4"), (3, 4));
    assert_eq!(numbers("MAP17"), (1, 17));
    assert_eq!(numbers("TITLE"), (1, 1));
    let values = values(|_| {});
    // The last of ID24's lists, as nothing says otherwise.
    assert_eq!((values.feature_level, values.game_mode), (8, 2));
}
