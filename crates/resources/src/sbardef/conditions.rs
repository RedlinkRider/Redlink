//! When the elements of a status bar show.

use redlink_definitions::LumpName;
use serde_json::Value;

use super::reader::{Reader, integer, optional_name};
use super::{StatusBarNumber, StatusBarWidget};
use crate::json_lump::Object;

/// Something that has to be so, or not to be so, for an element to show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusBarCondition {
    /// What is asked.
    pub test: StatusBarTest,
    /// The answer that lets the element show.
    pub expected: bool,
}

/// A question about the game or the screen. Weapons and ammunition are
/// numbered as in DeHackEd, items as the pickup types of ID24.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusBarTest {
    /// Is the weapon owned?
    WeaponOwned(i32),
    /// Is it the ready weapon?
    WeaponReady(i32),
    /// Does the weapon use ammunition?
    WeaponUsesAmmo(i32),
    /// Does the ready weapon use ammunition?
    ReadyWeaponUsesAmmo,
    /// Does the ready weapon use this kind of ammunition?
    ReadyAmmoIs(i32),
    /// Is a weapon of the slot owned?
    SlotOwned(i32),
    /// Is the ready weapon in the slot?
    SlotReady(i32),
    /// Does the player have the item?
    ItemHeld(i32),
    /// Does the game have at least this feature level? They are numbered in
    /// the order of [`Executable`](crate::Executable).
    FeatureLevel(i32),
    /// Is it a game of this kind? 0 is a single player's.
    Session(i32),
    /// Is it this kind of game? They are numbered in the order of
    /// [`GameMode`](crate::GameMode).
    GameMode(i32),
    /// Is the screen narrower than 4:3?
    Compact,
    /// Is the screen wider than 4:3?
    Wide,
    /// Is the map in one of these states?
    Automap {
        /// It fills the view.
        open: bool,
        /// It lies over the view.
        overlay: bool,
        /// It is closed.
        closed: bool,
    },
    /// Do the player's settings show the widget?
    WidgetShown(StatusBarWidget),
    /// Is the number at least this large?
    AtLeast(StatusBarNumber, i32),
    /// Is it this episode, counted from 1?
    Episode(i32),
    /// Is there such a picture?
    PictureExists(Option<LumpName>),
}

impl StatusBarCondition {
    pub(super) fn read<'a>(
        reader: &mut Reader<'a>,
        condition: &'a Object,
    ) -> Result<Self, String> {
        use StatusBarNumber as Number;
        use StatusBarTest as Test;

        const FIELDS: [&str; 5] =
            ["condition", "param", "param2", "param_string", "comment"];
        reader.check_fields("condition", condition, &FIELDS);
        let param = integer(condition, "param")?;
        let of = integer(condition, "param2")?;
        let at_least = |number| Test::AtLeast(number, param);
        let kind = condition.get("condition").and_then(Value::as_u64);
        let (test, expected) = match kind {
            Some(0) => (Test::WeaponOwned(param), true),
            Some(1) => (Test::WeaponReady(param), true),
            Some(2) => (Test::WeaponReady(param), false),
            Some(3) => (Test::WeaponUsesAmmo(param), true),
            Some(4) => (Test::ReadyWeaponUsesAmmo, true),
            Some(5) => (Test::ReadyAmmoIs(param), true),
            Some(6) => (Test::SlotOwned(param), true),
            Some(7) => (Test::SlotOwned(param), false),
            Some(8) => (Test::SlotReady(param), true),
            Some(9) => (Test::SlotReady(param), false),
            Some(10) => (Test::ItemHeld(param), true),
            Some(11) => (Test::ItemHeld(param), false),
            Some(12) => (Test::FeatureLevel(param), true),
            Some(13) => (Test::FeatureLevel(param), false),
            Some(14) => (Test::Session(param), true),
            Some(15) => (Test::Session(param), false),
            Some(16) => (Test::GameMode(param), true),
            // The specification describes 17 as it does 16; ports take the
            // opposite.
            Some(17) => (Test::GameMode(param), false),
            Some(18) => (Test::Compact, switch(param)?),
            Some(19) => {
                let automap = Test::Automap {
                    open: param & 1 != 0,
                    overlay: param & 2 != 0,
                    closed: param & 4 != 0,
                };
                (automap, true)
            }
            Some(kind @ 20..=21) => {
                let widget = StatusBarWidget::read(condition, "param_string")?;
                (Test::WidgetShown(widget), kind == 20)
            }
            Some(22) => (Test::WeaponOwned(param), false),
            Some(kind @ 23..=30) => {
                let number = match kind {
                    23 | 24 => Number::Health,
                    25 | 26 => Number::HealthPercent,
                    27 | 28 => Number::Armor,
                    _ => Number::ArmorPercent,
                };
                (at_least(number), kind % 2 == 1)
            }
            Some(kind @ 31..=38) => {
                let number = match kind {
                    31 | 32 => Number::ReadyAmmo,
                    33 | 34 => Number::ReadyAmmoPercent,
                    35 | 36 => Number::Ammo(of),
                    _ => Number::AmmoPercent(of),
                };
                (at_least(number), kind % 2 == 1)
            }
            Some(39) => (Test::Wide, switch(param)?),
            Some(40) => (Test::Episode(param), true),
            Some(41) => (at_least(Number::Level), true),
            Some(42) => (at_least(Number::Level), false),
            Some(kind @ 43..=44) => {
                let picture = optional_name(condition, "param_string")?;
                (Test::PictureExists(picture), kind == 44)
            }
            Some(kind @ 45..=60) => {
                let number = match kind {
                    45 | 46 => Number::Kills,
                    47 | 48 => Number::Items,
                    49 | 50 => Number::Secrets,
                    51 | 52 => Number::KillsPercent,
                    53 | 54 => Number::ItemsPercent,
                    55 | 56 => Number::SecretsPercent,
                    57 | 58 => Number::PowerSeconds(of),
                    _ => Number::PowerPercent(of),
                };
                (at_least(number), kind % 2 == 0)
            }
            _ => return Err("`condition` needs to be from 0 to 60".to_owned()),
        };
        Ok(Self { test, expected })
    }
}

/// A parameter that is a switch.
fn switch(param: i32) -> Result<bool, String> {
    match param {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("`param` needs to be 0 or 1".to_owned()),
    }
}
