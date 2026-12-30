//! The weapons and ammunition that patches for ID24 add.

use super::{AmmoDefinition, GameDefinitions, WeaponDefinition};
use crate::CompatibilityStandard;
use crate::actors::{AmmoType, WeaponType};

impl GameDefinitions {
    /// The most weapons and kinds of ammunition a game can have.
    pub const MOST_WEAPONS: usize = 64;
    /// See [`Self::MOST_WEAPONS`].
    pub const MOST_AMMO_TYPES: usize = 32;

    /// The weapon with this number in patches, if the game has it.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::WeaponType;
    ///
    /// let mut game = GameDefinitions::with_id24().clone();
    /// assert_eq!(game.weapon_numbered(8), Some(WeaponType::SuperShotgun));
    /// assert_eq!(game.weapon_numbered(100), None);
    /// let added = game.add_weapon(100);
    /// assert_eq!(added, Some(WeaponType::Added(0)));
    /// assert_eq!(game.weapon_numbered(100), added);
    /// ```
    #[must_use]
    pub fn weapon_numbered(&self, number: u32) -> Option<WeaponType> {
        let known = WeaponType::numbered(number)
            .filter(|weapon| weapon.index() < self.weapons.len());
        known.or_else(|| {
            place_of(&self.added_weapons, number).map(WeaponType::Added)
        })
    }

    /// The kind of ammunition with this number in patches, if the game has it.
    /// See the [example](Self::add_ammo).
    #[must_use]
    pub fn ammo_numbered(&self, number: u32) -> Option<AmmoType> {
        let known = AmmoType::numbered(number)
            .filter(|kind| kind.index() < self.ammunition.len());
        known
            .or_else(|| place_of(&self.added_ammo, number).map(AmmoType::Added))
    }

    /// The weapon with this number, as a new one if the game lacks it. `None`
    /// if patches cannot add the number, as before ID24, or if there are
    /// [too many](Self::MOST_WEAPONS). See the
    /// [example](Self::weapon_numbered).
    pub fn add_weapon(&mut self, number: u32) -> Option<WeaponType> {
        if self.weapon_numbered(number).is_none() {
            if !self.takes_new_weapon(number)
                || self.weapons.len() >= Self::MOST_WEAPONS
            {
                return None;
            }
            self.added_weapons.push(number);
            self.weapons.push(WeaponDefinition::default());
        }
        self.weapon_numbered(number)
    }

    /// The ammunition with this number, as [`Self::add_weapon`] does it.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// let mut game = GameDefinitions::with_id24().clone();
    /// assert_eq!(game.add_ammo(100), Some(AmmoType::Added(0)));
    /// assert_eq!(game.ammo_numbered(100), Some(AmmoType::Added(0)));
    /// // The original's number for no ammunition.
    /// assert_eq!(game.add_ammo(5), None);
    /// ```
    pub fn add_ammo(&mut self, number: u32) -> Option<AmmoType> {
        if self.ammo_numbered(number).is_none() {
            if number == NO_AMMO
                || !self.takes_new_weapon(number)
                || self.ammunition.len() >= Self::MOST_AMMO_TYPES
            {
                return None;
            }
            self.added_ammo.push(number);
            self.ammunition.push(AmmoDefinition::default());
        }
        self.ammo_numbered(number)
    }

    /// Whether patches can add a weapon or ammunition with this number.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// assert!(GameDefinitions::with_id24().takes_new_weapon(100));
    /// assert!(!GameDefinitions::builtin().takes_new_weapon(100));
    /// ```
    #[must_use]
    pub fn takes_new_weapon(&self, number: u32) -> bool {
        self.newest_standard().includes(CompatibilityStandard::Id24)
            && self.takes_new_number(number)
    }
}

/// The original's number for no ammunition. Source: `am_noammo`.
const NO_AMMO: u32 = 5;

/// The places of `added` numbers.
pub(super) fn places(added: &[u32]) -> impl Iterator<Item = u8> {
    (0..=u8::MAX).take(added.len())
}

fn place_of(added: &[u32], number: u32) -> Option<u8> {
    let place = added.iter().position(|&it| it == number)?;
    u8::try_from(place).ok()
}
