//! What a status bar can ask for, and the answers.

use redlink_resources::{
    StatusBarCondition, StatusBarNumber, StatusBarTest, StatusBarWidget,
};

use super::CLASSIC_WIDTH;
use crate::ScreenPictures;

/// What the status bars of a WAD can ask for, as plain values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatusBarValues {
    pub health: i32,
    pub armor: i32,
    /// What the worn armor gives; at least 1.
    pub full_armor: i32,
    pub weapons: Vec<StatusBarWeapon>,
    /// The number of the weapon in hand.
    pub ready_weapon: i32,
    pub ammo: Vec<StatusBarAmmo>,
    /// One bit for each item held, by its pickup type in ID24.
    pub items: u32,
    /// In the order of [`StatusBarNumber::PowerSeconds`].
    pub powers: [StatusBarPower; 6],
    pub kills: StatusBarCount,
    pub items_found: StatusBarCount,
    pub secrets: StatusBarCount,
    /// The place of the feature level among those of ID24.
    pub feature_level: i32,
    /// The place of the kind of game among those of ID24.
    pub game_mode: i32,
    pub episode: i32,
    pub level: i32,
    pub automap_open: bool,
    /// The widgets that the player's settings hide.
    pub hidden_widgets: Vec<StatusBarWidget>,
}

/// A weapon of the game, numbered as in patches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusBarWeapon {
    pub number: i32,
    pub owned: bool,
    pub slot: i32,
    /// The number of the ammunition it uses, if any.
    pub ammo: Option<i32>,
}

/// A kind of ammunition, numbered as in patches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusBarAmmo {
    pub number: i32,
    pub held: i32,
    pub most: i32,
}

/// What is left of a power.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StatusBarPower {
    pub seconds: i32,
    pub percent: i32,
}

/// How many of something on the map are found.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StatusBarCount {
    pub found: i32,
    pub all: i32,
}

impl StatusBarCount {
    /// All of nothing are found.
    fn percent(self) -> i32 {
        if self.all > 0 { share(self.found, self.all) } else { 100 }
    }
}

/// `part` of `whole` in percent.
fn share(part: i32, whole: i32) -> i32 {
    (i64::from(part) * 100 / i64::from(whole.max(1))) as i32
}

impl StatusBarValues {
    /// The number asked for; `None` if there is no such weapon, ammunition or
    /// power.
    #[must_use]
    pub fn number(&self, number: StatusBarNumber) -> Option<i32> {
        use StatusBarNumber as Number;

        let share_of = |ammo: StatusBarAmmo| {
            (ammo.most > 0).then(|| share(ammo.held, ammo.most))
        };
        let power = |number: i32| {
            self.powers.get(usize::try_from(number).ok()?).copied()
        };
        Some(match number {
            Number::Health | Number::HealthPercent => self.health,
            Number::Armor => self.armor,
            Number::ArmorPercent => share(self.armor, self.full_armor),
            // There are no other players.
            Number::Frags => 0,
            Number::Ammo(ammo) => self.ammo(ammo)?.held,
            Number::AmmoPercent(ammo) => share_of(self.ammo(ammo)?)?,
            Number::MaxAmmo(ammo) => self.ammo(ammo)?.most,
            Number::ReadyAmmo => self.ammo_of(self.ready_weapon)?.held,
            Number::ReadyAmmoPercent => {
                share_of(self.ammo_of(self.ready_weapon)?)?
            }
            Number::WeaponAmmo(weapon) => self.ammo_of(weapon)?.held,
            Number::WeaponMaxAmmo(weapon) => self.ammo_of(weapon)?.most,
            Number::Kills => self.kills.found,
            Number::Items => self.items_found.found,
            Number::Secrets => self.secrets.found,
            Number::KillsPercent => self.kills.percent(),
            Number::ItemsPercent => self.items_found.percent(),
            Number::SecretsPercent => self.secrets.percent(),
            Number::MaxKills => self.kills.all,
            Number::MaxItems => self.items_found.all,
            Number::MaxSecrets => self.secrets.all,
            Number::PowerSeconds(number) => power(number)?.seconds,
            Number::PowerPercent(number) => power(number)?.percent,
            Number::Level => self.level,
        })
    }

    fn weapon(&self, number: i32) -> Option<StatusBarWeapon> {
        self.weapons.iter().find(|it| it.number == number).copied()
    }

    fn ammo(&self, number: i32) -> Option<StatusBarAmmo> {
        self.ammo.iter().find(|it| it.number == number).copied()
    }

    /// The ammunition of a weapon.
    fn ammo_of(&self, weapon: i32) -> Option<StatusBarAmmo> {
        self.ammo(self.weapon(weapon)?.ammo?)
    }

    /// Whether an element with these conditions shows on a screen this wide.
    /// A question without an answer, such as that for the ammunition of the
    /// fists, hides it.
    #[must_use]
    pub fn allow(
        &self,
        conditions: &[StatusBarCondition],
        screen_width: f32,
        pictures: &ScreenPictures,
    ) -> bool {
        conditions.iter().all(|condition| {
            self.answer(condition.test, screen_width, pictures)
                == Some(condition.expected)
        })
    }

    fn answer(
        &self,
        test: StatusBarTest,
        screen_width: f32,
        pictures: &ScreenPictures,
    ) -> Option<bool> {
        use StatusBarTest as Test;

        let uses_ammo = |number: i32| {
            self.weapon(number).is_some_and(|it| it.ammo.is_some())
        };
        Some(match test {
            Test::WeaponOwned(number) => {
                self.weapon(number).is_some_and(|it| it.owned)
            }
            Test::WeaponReady(number) => self.ready_weapon == number,
            Test::WeaponUsesAmmo(number) => uses_ammo(number),
            Test::ReadyWeaponUsesAmmo => uses_ammo(self.ready_weapon),
            Test::ReadyAmmoIs(ammo) => {
                self.ammo_of(self.ready_weapon)?.number == ammo
            }
            Test::SlotOwned(slot) => {
                self.weapons.iter().any(|it| it.slot == slot && it.owned)
            }
            Test::SlotReady(slot) => {
                self.weapon(self.ready_weapon)?.slot == slot
            }
            Test::ItemHeld(item) => {
                let item = u32::try_from(item).ok();
                let bit = item.and_then(|item| 1_u32.checked_shl(item));
                self.items & bit.unwrap_or(0) != 0
            }
            Test::FeatureLevel(level) => self.feature_level >= level,
            Test::Session(kind) => kind == 0,
            Test::GameMode(mode) => self.game_mode == mode,
            // Half a unit allows for sizes in whole pixels.
            Test::Compact => screen_width < CLASSIC_WIDTH - 0.5,
            Test::Wide => screen_width > CLASSIC_WIDTH + 0.5,
            // No map of Redlink's lies over the view.
            Test::Automap { open, overlay: _, closed } => {
                if self.automap_open {
                    open
                } else {
                    closed
                }
            }
            Test::WidgetShown(widget) => !self.hidden_widgets.contains(&widget),
            Test::AtLeast(number, least) => self.number(number)? >= least,
            Test::Episode(episode) => self.episode == episode,
            Test::PictureExists(name) => {
                name.is_some_and(|name| pictures.get(name).is_some())
            }
        })
    }
}
