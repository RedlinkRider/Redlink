//! The codes that cheats are typed by.

use super::GameDefinitions;
use super::read::{CHEATS, rows};

/// A cheat with a code of its own, in the order DeHackEd patches list them.
///
/// ```
/// use redlink_definitions::{Cheat, GameDefinitions};
///
/// let mut game = GameDefinitions::builtin().clone();
/// assert_eq!(game.cheat_code(Cheat::GodMode), "iddqd");
/// assert!(game.replace_cheat("God mode", "Mighty"));
/// assert_eq!(game.cheat_code(Cheat::GodMode), "mighty");
/// assert!(!game.replace_cheat("Free pizza", "pizza"));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cheat {
    /// Another song, by the two digits typed next.
    Music,
    /// The chainsaw and a moment of invulnerability.
    Choppers,
    /// God mode.
    GodMode,
    /// Every weapon, key and round of ammunition.
    AllWeaponsAndKeys,
    /// The same without keys.
    AllWeapons,
    /// Passing through walls, by the code of Doom.
    NoClipping,
    /// Passing through walls, by the code of Doom II.
    NoClippingDoomII,
    /// The invulnerability sphere.
    Invulnerability,
    /// The berserk pack.
    Strength,
    /// The partial invisibility sphere.
    Invisibility,
    /// The radiation suit.
    RadiationSuit,
    /// The computer map.
    ComputerMap,
    /// The light amplification visor.
    LightAmplification,
    /// The message that lists the six powers above.
    Behold,
    /// Another level, by the two digits typed next.
    LevelWarp,
    /// The player's angle and position.
    Position,
    /// The next stage of the automap: every line, then things too.
    AutomapReveal,
}

impl Cheat {
    /// Every cheat, in the order of the table.
    pub const ALL: [Self; 17] = [
        Self::Music,
        Self::Choppers,
        Self::GodMode,
        Self::AllWeaponsAndKeys,
        Self::AllWeapons,
        Self::NoClipping,
        Self::NoClippingDoomII,
        Self::Invulnerability,
        Self::Strength,
        Self::Invisibility,
        Self::RadiationSuit,
        Self::ComputerMap,
        Self::LightAmplification,
        Self::Behold,
        Self::LevelWarp,
        Self::Position,
        Self::AutomapReveal,
    ];
}

/// The columns of the table: the codes, and the names in patches.
pub(super) fn codes_and_names()
-> impl Iterator<Item = (&'static str, &'static str)> {
    rows(CHEATS)
        .filter_map(|row| row.split_once(' '))
        .map(|(code, name)| (code, name.trim()))
}

impl GameDefinitions {
    /// The code of a cheat, in small letters; empty if a patch took it away.
    /// See the [example](Cheat).
    #[must_use]
    pub fn cheat_code(&self, cheat: Cheat) -> &str {
        self.cheats.get(cheat as usize).map_or("", String::as_str)
    }

    /// Replaces the code of the cheat that DeHackEd patches call `name`, and
    /// returns whether there is one. See the [example](Cheat).
    pub fn replace_cheat(&mut self, name: &str, code: &str) -> bool {
        let index =
            codes_and_names().position(|(_, it)| it.eq_ignore_ascii_case(name));
        let old = index.and_then(|index| self.cheats.get_mut(index));
        let found = old.is_some();
        if let Some(old) = old {
            *old = code.to_ascii_lowercase();
        }
        found
    }
}
