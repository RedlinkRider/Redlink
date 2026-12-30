//! When the player can choose a weapon, and which comes first.

use crate::LumpName;

/// How the player comes to have a weapon in hand, by ID24's fields.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_definitions::actors::WeaponType;
///
/// let game = GameDefinitions::builtin();
/// let fist = game.weapon(WeaponType::Fist).choice;
/// assert_eq!((fist.slot, fist.slot_priority), (1, 0));
/// assert!(fist.initial_owned && !fist.starts_raised());
/// // Not with the chainsaw, number 7, unless berserk, item 18, is on.
/// assert!(fist.allows(|_| false, |_| false));
/// assert!(!fist.allows(|weapon| weapon == 7, |_| false));
/// assert!(fist.allows(|weapon| weapon == 7, |item| item == 18));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponChoice {
    /// The number key that chooses it. Source: `Slot`.
    pub slot: i32,
    /// The highest of a slot comes first. Source: `Slot Priority`.
    pub slot_priority: i32,
    /// The highest comes first when another is out of ammunition. Source:
    /// `Switch Priority`.
    pub switch_priority: i32,
    /// Whether the player starts with it. Source: `Initial Owned`.
    pub initial_owned: bool,
    /// Whether the player starts with it in hand. Source: `Initial Raised`.
    pub initial_raised: bool,
    /// Its picture in a menu of weapons, which Redlink does not have. Source:
    /// `Carousel icon`.
    pub icon: LumpName,
    /// The number of a weapon that keeps this one from being chosen. Source:
    /// `No switch with owned weapon`.
    pub barred_by_weapon: Option<u32>,
    /// The number of a weapon that lets it be chosen all the same. Source:
    /// `Allow switch with owned weapon`.
    pub allowed_by_weapon: Option<u32>,
    /// An item that keeps it from being chosen, by the numbers of `Pickup
    /// item type`. Source: `No switch with owned item`.
    pub barred_by_item: Option<u32>,
    /// An item that lets it be chosen all the same. Source: `Allow switch
    /// with owned item`.
    pub allowed_by_item: Option<u32>,
}

impl WeaponChoice {
    /// Whether the player starts with it in hand. See the [example](Self).
    #[must_use]
    pub const fn starts_raised(&self) -> bool {
        self.initial_owned && self.initial_raised
    }

    /// Whether the player can choose the weapon, going by the numbers of the
    /// weapons and items at hand. See the [example](Self).
    #[must_use]
    pub fn allows(
        &self,
        owns_weapon: impl Fn(u32) -> bool,
        owns_item: impl Fn(u32) -> bool,
    ) -> bool {
        let barred = self.barred_by_weapon.is_some_and(&owns_weapon)
            && !self.allowed_by_weapon.is_some_and(&owns_weapon);
        let barred = barred || self.barred_by_item.is_some_and(&owns_item);
        !barred || self.allowed_by_item.is_some_and(&owns_item)
    }
}

impl Default for WeaponChoice {
    fn default() -> Self {
        Self {
            slot: -1,
            slot_priority: -1,
            switch_priority: -1,
            initial_owned: false,
            initial_raised: false,
            icon: "SMUNKN".parse().unwrap_or_default(),
            barred_by_weapon: None,
            allowed_by_weapon: None,
            barred_by_item: None,
            allowed_by_item: None,
        }
    }
}
