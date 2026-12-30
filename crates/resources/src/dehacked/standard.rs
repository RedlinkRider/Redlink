//! Which standard a patch was written for, by what it says.

use redlink_definitions::CompatibilityStandard;

use super::{Block, BlockKind, Patch, Property, read};

/// The versions that patches name to use what each standard adds. Source:
/// DECOHack and the ID24 specification.
const MBF21_VERSION: i32 = 2021;
const ID24_VERSION: i32 = 2024;

/// The numbers that rows of ID24 have. Source: the ID24 specification.
const ID24_NUMBERS: std::ops::RangeInclusive<u32> = 0x9000_0000..=0xBFFF_FFFF;

/// The properties that only ID24 has, in lower case. `Dropped item` is not one,
/// as older ports had it.
const THING_PROPERTIES: [&str; 12] = [
    "id24 bits",
    "min respawn tics",
    "respawn dice",
    "pickup ammo type",
    "pickup ammo category",
    "pickup weapon type",
    "pickup item type",
    "pickup bonus count",
    "pickup sound",
    "pickup message",
    "translation",
    "self damage factor",
];
const FRAME_PROPERTIES: [&str; 1] = ["tranmap"];
const WEAPON_PROPERTIES: [&str; 10] = [
    "slot",
    "slot priority",
    "switch priority",
    "initial owned",
    "initial raised",
    "carousel icon",
    "allow switch with owned weapon",
    "no switch with owned weapon",
    "allow switch with owned item",
    "no switch with owned item",
];
const AMMO_PROPERTIES: [&str; 15] = [
    "initial ammo",
    "max upgraded ammo",
    "box ammo",
    "backpack ammo",
    "weapon ammo",
    "dropped ammo",
    "dropped box ammo",
    "dropped backpack ammo",
    "dropped weapon ammo",
    "deathmatch weapon ammo",
    "skill 1 multiplier",
    "skill 2 multiplier",
    "skill 3 multiplier",
    "skill 4 multiplier",
    "skill 5 multiplier",
];

impl Patch {
    /// The standard that the patch needs, if it shows one: by the version it
    /// names, or by what only ID24 has.
    ///
    /// ```
    /// use redlink_definitions::CompatibilityStandard::{Id24, Mbf21};
    /// use redlink_resources::dehacked::Patch;
    ///
    /// let standard = |text: &str| Patch::read(text.as_bytes()).standard();
    /// assert_eq!(standard("Doom version = 2021\n"), Some(Mbf21));
    /// assert_eq!(standard("Doom version = 2024\n"), Some(Id24));
    /// assert_eq!(standard("Thing 2\nRespawn dice = 9\n"), Some(Id24));
    /// assert_eq!(standard("Thing 2\nHit points = 9\n"), None);
    /// ```
    #[must_use]
    pub fn standard(&self) -> Option<CompatibilityStandard> {
        let shows_id24 = self.versions.contains(&ID24_VERSION)
            || self.blocks.iter().any(Block::shows_id24);
        if shows_id24 {
            return Some(CompatibilityStandard::Id24);
        }
        let names_mbf21 = self.versions.contains(&MBF21_VERSION);
        names_mbf21.then_some(CompatibilityStandard::Mbf21)
    }
}

impl Block {
    fn shows_id24(&self) -> bool {
        let number = match self.kind {
            BlockKind::Thing(number)
            | BlockKind::Frame(number)
            | BlockKind::Pointer { frame: number }
            | BlockKind::Weapon(number)
            | BlockKind::Ammo(number) => Some(number),
            _ => None,
        };
        number.is_some_and(|number| ID24_NUMBERS.contains(&number))
            || self.properties.iter().any(|it| {
                self.kind.is_id24_property(&it.name)
                    || self.kind.names_id24_row(it)
            })
    }
}

impl BlockKind {
    /// Whether only ID24 has a property of this name in such a block.
    pub(super) fn is_id24_property(&self, name: &str) -> bool {
        let names: &[&str] = match self {
            Self::Thing(_) => &THING_PROPERTIES,
            Self::Frame(_) => &FRAME_PROPERTIES,
            Self::Weapon(_) => &WEAPON_PROPERTIES,
            Self::Ammo(_) => &AMMO_PROPERTIES,
            _ => &[],
        };
        names.iter().any(|it| it.eq_ignore_ascii_case(name))
    }

    /// Whether a property has the number of a row of ID24, in its name or as
    /// its value, or the name of a string that only ID24 lets patches have.
    fn names_id24_row(&self, property: &Property) -> bool {
        let name = property.name.to_ascii_lowercase();
        if *self == Self::Strings {
            return name.starts_with("user_") || name.starts_with("id24_");
        }
        let number = match self {
            // Flags may be any number.
            Self::Thing(_) | Self::Frame(_) | Self::Weapon(_)
                if !name.ends_with("bits") =>
            {
                property.number().map(i32::cast_unsigned)
            }
            Self::Pointer { .. } => property.number().map(i32::cast_unsigned),
            Self::ActionFunctions => name
                .strip_prefix("frame")
                .and_then(|frame| read::row_number(frame.trim())),
            Self::Names(_) => read::row_number(&name),
            _ => None,
        };
        number.is_some_and(|number| ID24_NUMBERS.contains(&number))
    }
}

#[cfg(test)]
mod tests;
