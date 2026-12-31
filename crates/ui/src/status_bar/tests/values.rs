//! Which elements show, and which numbers they ask for.

use redlink_resources::{
    StatusBarCondition, StatusBarNumber as Number, StatusBarTest as Test,
    StatusBarWidget,
};

use super::{name, pictures, values};
use crate::{StatusBarCount, StatusBarPower, StatusBarValues};

/// Whether an element shows on a 4:3 screen that asks for `test` to be so and
/// one that asks for the opposite.
fn shows(values: &StatusBarValues, test: Test) -> [bool; 2] {
    [true, false].map(|expected| {
        let condition = StatusBarCondition { test, expected };
        values.allow(&[condition], 320.0, &pictures())
    })
}

const YES: [bool; 2] = [true, false];
const NO: [bool; 2] = [false, true];
const NEITHER: [bool; 2] = [false, false];

#[test]
fn conditions_ask_for_weapons() {
    let values = values();
    let shows = |test| shows(&values, test);
    assert_eq!(shows(Test::WeaponOwned(1)), YES);
    assert_eq!(shows(Test::WeaponOwned(2)), NO);
    assert_eq!(shows(Test::WeaponOwned(9)), NO);
    assert_eq!(shows(Test::WeaponReady(1)), YES);
    assert_eq!(shows(Test::WeaponReady(0)), NO);
    assert_eq!(shows(Test::WeaponUsesAmmo(0)), NO);
    assert_eq!(shows(Test::ReadyWeaponUsesAmmo), YES);
    assert_eq!(shows(Test::ReadyAmmoIs(0)), YES);
    assert_eq!(shows(Test::ReadyAmmoIs(1)), NO);
    assert_eq!(shows(Test::SlotOwned(1)), YES);
    assert_eq!(shows(Test::SlotOwned(3)), NO);
    assert_eq!(shows(Test::SlotReady(2)), YES);
    assert_eq!(shows(Test::SlotReady(1)), NO);
}

#[test]
fn the_fists_have_no_ammunition_to_ask_for() {
    let values = StatusBarValues { ready_weapon: 0, ..values() };
    let shows = |test| shows(&values, test);
    assert_eq!(shows(Test::ReadyWeaponUsesAmmo), NO);
    assert_eq!(shows(Test::ReadyAmmoIs(0)), NEITHER);
    assert_eq!(shows(Test::AtLeast(Number::ReadyAmmo, 0)), NEITHER);
    assert_eq!(shows(Test::AtLeast(Number::Ammo(9), 0)), NEITHER);
}

#[test]
fn conditions_ask_for_the_game_and_the_screen() {
    let mut values = StatusBarValues {
        items: 1 << 7 | 1 << 14,
        feature_level: 5,
        game_mode: 2,
        episode: 3,
        hidden_widgets: vec![StatusBarWidget::Time],
        ..values()
    };
    let ask = |test| shows(&values, test);
    assert_eq!(ask(Test::ItemHeld(14)), YES);
    assert_eq!([ask(Test::ItemHeld(1)), ask(Test::ItemHeld(-1))], [NO; 2]);
    assert_eq!(ask(Test::ItemHeld(99)), NO);
    let levels = [4, 5, 6].map(|level| ask(Test::FeatureLevel(level)));
    assert_eq!(levels, [YES, YES, NO]);
    assert_eq!([0, 1].map(|kind| ask(Test::Session(kind))), [YES, NO]);
    assert_eq!([2, 0].map(|mode| ask(Test::GameMode(mode))), [YES, NO]);
    assert_eq!([3, 1].map(|it| ask(Test::Episode(it))), [YES, NO]);
    assert_eq!(ask(Test::WidgetShown(StatusBarWidget::Time)), NO);
    assert_eq!(ask(Test::WidgetShown(StatusBarWidget::Message)), YES);
    assert_eq!(ask(Test::PictureExists(Some(name("BOX")))), YES);
    assert_eq!(ask(Test::PictureExists(Some(name("NOTHING")))), NO);
    assert_eq!(ask(Test::PictureExists(None)), NO);
    let map = |open| Test::Automap { open, overlay: false, closed: !open };
    assert_eq!([map(true), map(false)].map(ask), [NO, YES]);
    values.automap_open = true;
    assert_eq!([map(true), map(false)].map(|it| shows(&values, it)), [YES, NO]);

    let widths = |test| {
        [250.0, 319.9, 320.0, 427.0].map(|width| {
            let condition = StatusBarCondition { test, expected: true };
            values.allow(&[condition], width, &pictures())
        })
    };
    assert_eq!(widths(Test::Compact), [true, false, false, false]);
    assert_eq!(widths(Test::Wide), [false, false, false, true]);
}

#[test]
fn all_conditions_have_to_be_so() {
    let owned = |weapon| StatusBarCondition {
        test: Test::WeaponOwned(weapon),
        expected: true,
    };
    let allow =
        |conditions: &[_]| values().allow(conditions, 320.0, &pictures());
    assert!(allow(&[]));
    assert!(allow(&[owned(0), owned(1)]));
    assert!(!allow(&[owned(0), owned(2)]));
}

#[test]
fn numbers_are_those_of_the_player() {
    let count = |found, all| StatusBarCount { found, all };
    let mut powers = [StatusBarPower::default(); 6];
    powers[2] = StatusBarPower { seconds: 30, percent: 50 };
    let values = StatusBarValues {
        armor: 150,
        full_armor: 200,
        powers,
        kills: count(1, 3),
        items_found: count(0, 0),
        secrets: count(5, 4),
        ..values()
    };
    let number = |number| values.number(number);
    assert_eq!(number(Number::Health), Some(100));
    assert_eq!(number(Number::Armor), Some(150));
    assert_eq!(number(Number::ArmorPercent), Some(75));
    assert_eq!(number(Number::Frags), Some(0));
    assert_eq!(number(Number::ReadyAmmo), Some(50));
    assert_eq!(number(Number::ReadyAmmoPercent), Some(25));
    assert_eq!(number(Number::MaxAmmo(1)), Some(50));
    assert_eq!(number(Number::WeaponAmmo(2)), Some(0));
    assert_eq!(number(Number::WeaponMaxAmmo(0)), None);
    assert_eq!(number(Number::KillsPercent), Some(33));
    // All of nothing are found, and one can find more than all.
    assert_eq!(number(Number::ItemsPercent), Some(100));
    assert_eq!(number(Number::SecretsPercent), Some(125));
    assert_eq!(number(Number::MaxSecrets), Some(4));
    assert_eq!(number(Number::PowerSeconds(2)), Some(30));
    assert_eq!(number(Number::PowerPercent(2)), Some(50));
    assert_eq!(number(Number::PowerSeconds(6)), None);
    assert_eq!(number(Number::PowerSeconds(-1)), None);
    assert_eq!(number(Number::Level), Some(7));
    // Lost health counts, however much it is.
    let dead = StatusBarValues { health: -30, ..values.clone() };
    assert_eq!(dead.number(Number::Health), Some(-30));
}
