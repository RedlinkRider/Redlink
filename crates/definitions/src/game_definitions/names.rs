//! The tables of names that patches change by number or by the old name.

use super::GameDefinitions;
use super::slots::Slots;
use crate::LumpName;

/// A table of names that states, things and maps refer to by number.
///
/// ```
/// use redlink_definitions::{GameDefinitions, NameTable, SoundEffect};
///
/// let mut game = GameDefinitions::builtin().clone();
/// let number = NameTable::Sounds.number_of("pistol").ok_or("no pistol")?;
/// let bow = NameTable::Sounds.lump("bow").ok_or("no name")?;
/// assert!(game.replace_name(NameTable::Sounds, number, bow));
/// assert_eq!(game.effect_lump(SoundEffect::Pistol), "DSBOW");
/// // Patches can add sounds, but no songs.
/// assert!(game.replace_name(NameTable::Sounds, 5_000, bow));
/// assert!(!game.replace_name(NameTable::Songs, 5_000, bow));
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameTable {
    /// The sprites, from 0. Source: `sprnames`.
    Sprites,
    /// The sound effects, from 1. Source: `S_sfx`.
    Sounds,
    /// The songs, from 1. Source: `S_music`.
    Songs,
}

impl NameTable {
    /// Every table.
    pub const ALL: [Self; 3] = [Self::Sprites, Self::Sounds, Self::Songs];

    /// The lump with this name in the table, which leaves out the `DS` of
    /// sounds and the `D_` of songs. `None` if no lump can have the name, or
    /// if a sprite's does not have four characters.
    ///
    /// ```
    /// use redlink_definitions::NameTable;
    ///
    /// let lump = |table: NameTable, name| {
    ///     table.lump(name).map(|lump| lump.as_str().to_owned())
    /// };
    /// assert_eq!(lump(NameTable::Songs, "e1m1").as_deref(), Some("D_E1M1"));
    /// assert_eq!(lump(NameTable::Songs, "tyrants"), None);
    /// assert_eq!(lump(NameTable::Sprites, "imp"), None);
    /// ```
    #[must_use]
    pub fn lump(self, name: &str) -> Option<LumpName> {
        if self == Self::Sprites && name.len() != 4 {
            return None;
        }
        LumpName::parse(&format!("{}{name}", self.prefix())).ok()
    }

    /// The number of what has this name in the original. See the
    /// [example](Self).
    #[must_use]
    pub fn number_of(self, name: &str) -> Option<u32> {
        let lump = self.lump(name)?;
        let names = GameDefinitions::builtin().names(self);
        let index = names.find(|&it| it == lump)?;
        u32::try_from(index).ok()
    }

    /// The first number that stands for something.
    const fn first(self) -> usize {
        match self {
            Self::Sprites => 0,
            Self::Sounds | Self::Songs => 1,
        }
    }

    const fn prefix(self) -> &'static str {
        match self {
            Self::Sprites => "",
            Self::Sounds => "DS",
            Self::Songs => "D_",
        }
    }
}

impl GameDefinitions {
    /// Changes the lump of a sprite, sound or song by number, or [adds] a sprite
    /// or sound. Returns whether there is one now.
    ///
    /// [adds]: Self::takes_new_numbers
    ///
    /// See the [example](NameTable).
    pub fn replace_name(
        &mut self,
        table: NameTable,
        number: u32,
        lump: LumpName,
    ) -> bool {
        let extends =
            table != NameTable::Songs && self.takes_new_number(number);
        let names = match table {
            NameTable::Sprites => &mut self.sprites,
            NameTable::Sounds => &mut self.sounds,
            NameTable::Songs => &mut self.music,
        };
        let index = usize::try_from(number).ok();
        let index = index.filter(|&index| index >= table.first());
        let Some(index) =
            index.filter(|&index| extends || names.get(index).is_some())
        else {
            return false;
        };
        names.set(index, lump);
        true
    }

    fn names(&self, table: NameTable) -> &Slots<LumpName> {
        match table {
            NameTable::Sprites => &self.sprites,
            NameTable::Sounds => &self.sounds,
            NameTable::Songs => &self.music,
        }
    }
}
