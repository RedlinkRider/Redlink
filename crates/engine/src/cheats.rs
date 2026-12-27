//! Input sequence recognition for classic Doom cheat codes.

use redlink_definitions::{Cheat, GameDefinitions};

/// A cheat action recognized from gameplay key input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheatAction {
    /// Warp using the two digits following `IDCLEV`.
    LevelWarp {
        /// First digit as a number from 0 to 9.
        first: u8,
        /// Second digit as a number from 0 to 9.
        second: u8,
    },
    /// Toggle god mode with `IDDQD`.
    GodMode,
    /// Every weapon, full ammunition and blue armor with `IDFA`.
    AllWeapons,
    /// The same and every key with `IDKFA`.
    AllWeaponsAndKeys,
    /// Toggle passing through walls and things with `IDCLIP` or
    /// `IDSPISPOPD`.
    NoClipping,
    /// The chainsaw and a moment of invulnerability with `IDCHOPPERS`.
    Choppers,
    /// The player's angle and position with `IDMYPOS`.
    Position,
    /// `IDBEHOLD` alone prompts for a power; followed by its letter, it
    /// toggles that power.
    Behold(Option<BeholdPower>),
    /// A music change with `IDMUS` and two digits; only its message exists
    /// until music does.
    Music {
        /// First digit as a number from 0 to 9.
        first: u8,
        /// Second digit as a number from 0 to 9.
        second: u8,
    },
    /// The next automap stage with `IDDT`: every line, then things too.
    AutomapReveal,
}

/// Recognizes cheat sequences from individual ASCII key presses.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_engine::{CheatAction, CheatInput};
///
/// let game = GameDefinitions::builtin();
/// let mut input = CheatInput::default();
/// let action = "iddqd".chars().find_map(|key| input.push(key, game));
/// assert_eq!(action, Some(CheatAction::GodMode));
/// assert!(action.is_some_and(CheatAction::refused_on_nightmare));
/// ```
#[derive(Clone, Debug, Default)]
pub struct CheatInput {
    recent: String,
}

/// A power `IDBEHOLD` toggles, by the letter typed after it. Source:
/// `cheat_powerup`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BeholdPower {
    /// Toggle invulnerability.
    Invulnerability,
    /// Grant the strength power.
    Strength,
    /// Toggle partial invisibility.
    Invisibility,
    /// Grant radiation protection.
    RadiationSuit,
    /// Reveal the computer map.
    ComputerMap,
    /// Grant light amplification.
    LightAmplification,
}

impl CheatAction {
    /// Whether the original's executables refuse it on Nightmare, as the
    /// `nightmare_refuses_cheats` flag follows. Only the level warp and the map
    /// cheat are always allowed. See the [example](CheatInput).
    #[must_use]
    pub const fn refused_on_nightmare(self) -> bool {
        !matches!(self, Self::LevelWarp { .. } | Self::AutomapReveal)
    }
}

impl CheatInput {
    /// Adds one typed character and returns the cheat of `game` it completes,
    /// if any. See the [example](Self).
    pub fn push(
        &mut self,
        character: char,
        game: &GameDefinitions,
    ) -> Option<CheatAction> {
        if !character.is_ascii_alphanumeric() {
            self.recent.clear();
            return None;
        }
        self.recent.push(character.to_ascii_lowercase());
        let codes = Cheat::ALL
            .map(|cheat| (cheat, game.cheat_code(cheat)))
            .into_iter()
            // A patch may leave a cheat without a code.
            .filter(|(_, code)| !code.is_empty());
        let longest = codes.clone().map(|(_, code)| code.len()).max()?;
        let action =
            codes.clone().find_map(|(cheat, code)| self.typed(cheat, code));
        match action {
            // The bare code only prompts, so a following letter still counts.
            None | Some(CheatAction::Behold(None)) => {
                let keep = longest.saturating_add(DIGITS);
                let extra = self.recent.len().saturating_sub(keep);
                self.recent.drain(..extra);
            }
            Some(_) => self.recent.clear(),
        }
        action
    }

    /// What `cheat` does if the input ends in its `code`.
    fn typed(&self, cheat: Cheat, code: &str) -> Option<CheatAction> {
        let behold = |power| CheatAction::Behold(Some(power));
        let action = match cheat {
            Cheat::Music => {
                let [first, second] = self.digits_after(code)?;
                return Some(CheatAction::Music { first, second });
            }
            Cheat::LevelWarp => {
                let [first, second] = self.digits_after(code)?;
                return Some(CheatAction::LevelWarp { first, second });
            }
            Cheat::Choppers => CheatAction::Choppers,
            Cheat::GodMode => CheatAction::GodMode,
            Cheat::AllWeaponsAndKeys => CheatAction::AllWeaponsAndKeys,
            Cheat::AllWeapons => CheatAction::AllWeapons,
            Cheat::NoClipping | Cheat::NoClippingDoomII => {
                CheatAction::NoClipping
            }
            Cheat::Invulnerability => behold(BeholdPower::Invulnerability),
            Cheat::Strength => behold(BeholdPower::Strength),
            Cheat::Invisibility => behold(BeholdPower::Invisibility),
            Cheat::RadiationSuit => behold(BeholdPower::RadiationSuit),
            Cheat::ComputerMap => behold(BeholdPower::ComputerMap),
            Cheat::LightAmplification => {
                behold(BeholdPower::LightAmplification)
            }
            Cheat::Behold => CheatAction::Behold(None),
            Cheat::Position => CheatAction::Position,
            Cheat::AutomapReveal => CheatAction::AutomapReveal,
        };
        self.recent.ends_with(code).then_some(action)
    }

    /// The two digits that end the input right after `code`.
    fn digits_after(&self, code: &str) -> Option<[u8; DIGITS]> {
        let digits = self.recent.len().checked_sub(DIGITS)?;
        let (before, digits) = self.recent.split_at_checked(digits)?;
        let digits: [u8; DIGITS] = digits.as_bytes().try_into().ok()?;
        let typed =
            before.ends_with(code) && digits.iter().all(u8::is_ascii_digit);
        typed.then(|| digits.map(|digit| digit - b'0'))
    }
}

/// How many digits follow the codes for music and levels.
const DIGITS: usize = 2;

#[cfg(test)]
mod tests {
    use redlink_definitions::GameDefinitions;

    use super::{BeholdPower, CheatAction, CheatInput};

    fn push(input: &mut CheatInput, character: char) -> Option<CheatAction> {
        input.push(character, GameDefinitions::builtin())
    }

    #[test]
    fn recognizes_idclev_digits_case_insensitively() {
        let mut input = CheatInput::default();
        let mut action = None;
        for character in "IDCLEV12".chars() {
            action = push(&mut input, character);
        }
        assert_eq!(
            action,
            Some(CheatAction::LevelWarp { first: 1, second: 2 })
        );
    }

    #[test]
    fn recognizes_iddqd_after_other_input() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "xiddqd".chars().map(|c| push(&mut input, c)).collect();
        assert_eq!(actions.last(), Some(&Some(CheatAction::GodMode)));
        assert!(actions.iter().rev().skip(1).all(Option::is_none));
    }

    #[test]
    fn recognizes_idfa_and_idkfa() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "idfaidkfa".chars().filter_map(|c| push(&mut input, c)).collect();
        assert_eq!(
            actions,
            [CheatAction::AllWeapons, CheatAction::AllWeaponsAndKeys]
        );
    }

    #[test]
    fn recognizes_both_no_clipping_codes() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "idclipidspispopd"
            .chars()
            .filter_map(|c| push(&mut input, c))
            .collect();
        assert_eq!(actions, [CheatAction::NoClipping, CheatAction::NoClipping]);
    }

    #[test]
    fn recognizes_idchoppers_and_idmypos() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "idchoppersidmypos"
            .chars()
            .filter_map(|c| push(&mut input, c))
            .collect();
        assert_eq!(actions, [CheatAction::Choppers, CheatAction::Position]);
    }

    #[test]
    fn idbehold_prompts_then_takes_a_power_letter() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "idbeholdsidbeholdx"
            .chars()
            .filter_map(|c| push(&mut input, c))
            .collect();
        assert_eq!(
            actions,
            [
                CheatAction::Behold(None),
                CheatAction::Behold(Some(BeholdPower::Strength)),
                CheatAction::Behold(None),
            ]
        );
    }

    #[test]
    fn idmus_takes_two_digits() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "idmus2xidmus35"
            .chars()
            .filter_map(|c| push(&mut input, c))
            .collect();
        assert_eq!(actions, [CheatAction::Music { first: 3, second: 5 }]);
    }

    #[test]
    fn recognizes_iddt_beside_iddqd() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "iddtiddqd".chars().filter_map(|c| push(&mut input, c)).collect();
        assert_eq!(actions, [CheatAction::AutomapReveal, CheatAction::GodMode]);
    }

    #[test]
    fn ignores_incomplete_or_non_numeric_codes() {
        let mut input = CheatInput::default();
        for character in "idclevx".chars() {
            assert_eq!(push(&mut input, character), None);
        }
    }

    #[test]
    fn a_patch_changes_the_codes() {
        let mut game = GameDefinitions::builtin().clone();
        for (name, code) in [
            ("God mode", "averylongcode"),
            ("Level Warp", "goto"),
            ("Ammo", ""),
        ] {
            assert!(game.replace_cheat(name, code));
        }
        let mut input = CheatInput::default();
        let actions: Vec<_> = "iddqdidfaaverylongcodegoto07"
            .chars()
            .filter_map(|c| input.push(c, &game))
            .collect();
        let warp = CheatAction::LevelWarp { first: 0, second: 7 };
        assert_eq!(actions, [CheatAction::GodMode, warp]);
    }
}
