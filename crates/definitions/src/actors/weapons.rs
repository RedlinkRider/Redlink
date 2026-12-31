//! Weapons and their ammunition.

use serde::{Deserialize, Serialize};

use super::ActorClass;

/// The number of the first row that ID24 adds to a table.
pub(crate) const ID24_FIRST: u32 = 0x9000_0000;

/// Kinds of ammunition, in the order of their numbers. Source: `ammotype_t`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AmmoType {
    /// Pistol and chaingun rounds.
    Bullets,
    /// Shotgun shells.
    Shells,
    /// Plasma rifle and BFG ammunition.
    Cells,
    /// Rocket launcher ammunition.
    Rockets,
    /// Incinerator and calamity blade ammunition, from ID24.
    Fuel,
    /// The kind that a patch adds at this place, from 0 on. See
    /// [`GameDefinitions::add_ammo`](crate::GameDefinitions::add_ammo).
    Added(u8),
}

impl AmmoType {
    /// Every kind of ammunition but those of patches. A game may lack the
    /// last, see
    /// [`GameDefinitions::ammo_types`](crate::GameDefinitions::ammo_types).
    ///
    /// ```
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// assert_eq!(AmmoType::ALL[2], AmmoType::Cells);
    /// ```
    pub const ALL: [Self; 5] =
        [Self::Bullets, Self::Shells, Self::Cells, Self::Rockets, Self::Fuel];

    /// The kind with this number in patches, where ID24's are from
    /// 0x9000_0000 on.
    ///
    /// ```
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// assert_eq!(AmmoType::numbered(3), Some(AmmoType::Rockets));
    /// assert_eq!(AmmoType::numbered(4), None);
    /// assert_eq!(AmmoType::numbered(0x9000_0000), Some(AmmoType::Fuel));
    /// ```
    #[must_use]
    pub fn numbered(number: u32) -> Option<Self> {
        numbered(&Self::ALL, 4, number)
    }

    /// Its place among all kinds, those of patches last.
    ///
    /// ```
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// assert_eq!(AmmoType::Shells.index(), 1);
    /// assert_eq!(AmmoType::Added(2).index(), AmmoType::ALL.len() + 2);
    /// ```
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Bullets => 0,
            Self::Shells => 1,
            Self::Cells => 2,
            Self::Rockets => 3,
            Self::Fuel => 4,
            Self::Added(place) => Self::ALL.len() + place as usize,
        }
    }
}

/// The one of `all` with this number, whose first `original` are Doom's.
fn numbered<T: Copy>(all: &[T], original: usize, number: u32) -> Option<T> {
    let (doom, id24) = all.split_at_checked(original)?;
    let (rows, index) = match number.checked_sub(ID24_FIRST) {
        Some(index) => (id24, index),
        None => (doom, number),
    };
    rows.get(usize::try_from(index).ok()?).copied()
}

/// The player's weapons. Source: `weapontype_t`; DECORATE: the weapon
/// class names.
///
/// ```
/// use redlink_definitions::actors::{ActorClass, WeaponType};
///
/// let weapon = WeaponType::SuperShotgun;
/// assert_eq!(weapon.class(), ActorClass::SuperShotgun);
/// ```
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum WeaponType {
    /// Fist weapon.
    Fist,
    /// Pistol weapon.
    Pistol,
    /// Shotgun weapon.
    Shotgun,
    /// Chaingun weapon.
    Chaingun,
    /// Rocket launcher weapon.
    RocketLauncher,
    /// Plasma rifle weapon.
    PlasmaRifle,
    /// BFG 9000 weapon.
    Bfg9000,
    /// Chainsaw weapon.
    Chainsaw,
    /// Super shotgun weapon.
    SuperShotgun,
    /// Incinerator weapon, from ID24.
    Incinerator,
    /// Calamity blade weapon, from ID24.
    CalamityBlade,
    /// The weapon that a patch adds at this place, from 0 on. See
    /// [`GameDefinitions::add_weapon`](crate::GameDefinitions::add_weapon).
    Added(u8),
}

impl WeaponType {
    /// Every weapon type but those of patches, in `weapontype_t` order. A game
    /// may lack the last two, see [`GameDefinitions::weapon_types`].
    ///
    /// [`GameDefinitions::weapon_types`]: crate::GameDefinitions::weapon_types
    pub const ALL: [Self; 11] = [
        Self::Fist,
        Self::Pistol,
        Self::Shotgun,
        Self::Chaingun,
        Self::RocketLauncher,
        Self::PlasmaRifle,
        Self::Bfg9000,
        Self::Chainsaw,
        Self::SuperShotgun,
        Self::Incinerator,
        Self::CalamityBlade,
    ];

    /// The weapon with this number in patches, where ID24's are from
    /// 0x9000_0000 on.
    ///
    /// ```
    /// use redlink_definitions::actors::WeaponType;
    ///
    /// assert_eq!(WeaponType::numbered(7), Some(WeaponType::Chainsaw));
    /// let blade = WeaponType::numbered(0x9000_0001);
    /// assert_eq!(blade, Some(WeaponType::CalamityBlade));
    /// ```
    #[must_use]
    pub fn numbered(number: u32) -> Option<Self> {
        numbered(&Self::ALL, 9, number)
    }

    /// Its place among all weapons, those of patches last.
    ///
    /// ```
    /// use redlink_definitions::actors::WeaponType;
    ///
    /// assert_eq!(WeaponType::Pistol.index(), 1);
    /// assert_eq!(WeaponType::Added(0).index(), WeaponType::ALL.len());
    /// ```
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Fist => 0,
            Self::Pistol => 1,
            Self::Shotgun => 2,
            Self::Chaingun => 3,
            Self::RocketLauncher => 4,
            Self::PlasmaRifle => 5,
            Self::Bfg9000 => 6,
            Self::Chainsaw => 7,
            Self::SuperShotgun => 8,
            Self::Incinerator => 9,
            Self::CalamityBlade => 10,
            Self::Added(place) => Self::ALL.len() + place as usize,
        }
    }

    /// The class holding this weapon's states. See the [example](Self).
    #[must_use]
    pub const fn class(self) -> ActorClass {
        match self {
            Self::Fist => ActorClass::Fist,
            Self::Pistol => ActorClass::Pistol,
            Self::Shotgun => ActorClass::Shotgun,
            Self::Chaingun => ActorClass::Chaingun,
            Self::RocketLauncher => ActorClass::RocketLauncher,
            Self::PlasmaRifle => ActorClass::PlasmaRifle,
            Self::Bfg9000 => ActorClass::Bfg9000,
            Self::Chainsaw => ActorClass::Chainsaw,
            Self::SuperShotgun => ActorClass::SuperShotgun,
            Self::Incinerator => ActorClass::Incinerator,
            Self::CalamityBlade => ActorClass::CalamityBlade,
            Self::Added(place) => ActorClass::AddedWeapon(place),
        }
    }
}

/// Weapon classes that also lie on the map.
pub const WEAPONS: [ActorClass; 9] = [
    ActorClass::Fist,
    ActorClass::Pistol,
    ActorClass::Shotgun,
    ActorClass::Chaingun,
    ActorClass::RocketLauncher,
    ActorClass::PlasmaRifle,
    ActorClass::Bfg9000,
    ActorClass::Chainsaw,
    ActorClass::SuperShotgun,
];

/// One of MBF21's flags of a weapon.
///
/// ```
/// use redlink_definitions::actors::WeaponFlag;
///
/// assert_eq!(WeaponFlag::from_name("silent"), Some(WeaponFlag::Silent));
/// assert_eq!(WeaponFlag::Silent.bit(), 2);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum WeaponFlag {
    /// Nothing the player hurts is pushed while this is in hand, as with the
    /// chainsaw.
    NoThrust = 0x1,
    /// Firing it alerts no monsters.
    Silent = 0x2,
    /// Waits for a new press of attack after a change to it, as the rocket
    /// launcher.
    NoAutoFire = 0x4,
    /// Monsters take it for a melee weapon and may keep away.
    FleeMelee = 0x8,
    /// Ammunition for another weapon may change it.
    AutoSwitchFrom = 0x10,
    /// No ammunition changes to it.
    NoAutoSwitchTo = 0x20,
}

/// The names patches give the flags.
const FLAG_NAMES: [(&str, WeaponFlag); 6] = [
    ("NOTHRUST", WeaponFlag::NoThrust),
    ("SILENT", WeaponFlag::Silent),
    ("NOAUTOFIRE", WeaponFlag::NoAutoFire),
    ("FLEEMELEE", WeaponFlag::FleeMelee),
    ("AUTOSWITCHFROM", WeaponFlag::AutoSwitchFrom),
    ("NOAUTOSWITCHTO", WeaponFlag::NoAutoSwitchTo),
];

impl WeaponFlag {
    /// The flag a patch calls `name`, in any case. See the [example](Self).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        FLAG_NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|&(_, flag)| flag)
    }

    /// Its bit in a number that has them all. See the [example](Self).
    #[must_use]
    pub const fn bit(self) -> u32 {
        self as u32
    }
}

/// MBF21's flags of a weapon. The original keeps these rules for single
/// weapons.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_definitions::actors::{WeaponFlag, WeaponFlags, WeaponType};
///
/// let saw = GameDefinitions::builtin().weapon(WeaponType::Chainsaw);
/// assert!(saw.flags.has(WeaponFlag::NoThrust));
/// assert!(!saw.flags.has(WeaponFlag::Silent));
/// assert_eq!(WeaponFlags::from_bits(0x29), saw.flags);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WeaponFlags(u32);

impl WeaponFlags {
    /// The flags with their bits in `bits`. See the [example](Self).
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Whether `flag` is among them. See the [example](Self).
    #[must_use]
    pub const fn has(self, flag: WeaponFlag) -> bool {
        self.0 & flag.bit() != 0
    }
}
