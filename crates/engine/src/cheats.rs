//! Input sequence recognition for classic Doom cheat codes.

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
/// use redlink_engine::{CheatAction, CheatInput};
///
/// let mut input = CheatInput::default();
/// let action = "iddqd".chars().find_map(|key| input.push(key));
/// assert_eq!(action, Some(CheatAction::GodMode));
/// assert!(action.is_some_and(CheatAction::refused_on_nightmare));
/// ```
#[derive(Clone, Debug, Default)]
pub struct CheatInput {
    recent: [u8; 10],
    len: usize,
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

impl BeholdPower {
    const fn from_letter(letter: u8) -> Option<Self> {
        Some(match letter {
            b'v' => Self::Invulnerability,
            b's' => Self::Strength,
            b'i' => Self::Invisibility,
            b'r' => Self::RadiationSuit,
            b'a' => Self::ComputerMap,
            b'l' => Self::LightAmplification,
            _ => return None,
        })
    }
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
    /// Adds one typed character and returns a completed cheat, if any.
    /// See the [example](Self).
    pub fn push(&mut self, character: char) -> Option<CheatAction> {
        let character = character.to_ascii_lowercase();
        if !character.is_ascii_alphanumeric() {
            self.len = 0;
            return None;
        }
        if self.len == self.recent.len() {
            self.recent.copy_within(1.., 0);
            self.len -= 1;
        }
        *self.recent.get_mut(self.len)? = character as u8;
        self.len += 1;
        let input = self.recent.get(..self.len)?;
        let codes = [
            (&b"iddqd"[..], CheatAction::GodMode),
            (b"idfa", CheatAction::AllWeapons),
            (b"idkfa", CheatAction::AllWeaponsAndKeys),
            (b"iddt", CheatAction::AutomapReveal),
            (b"idclip", CheatAction::NoClipping),
            (b"idspispopd", CheatAction::NoClipping),
            (b"idchoppers", CheatAction::Choppers),
            (b"idmypos", CheatAction::Position),
        ];
        if let Some(&(_, action)) =
            codes.iter().find(|(code, _)| input.ends_with(code))
        {
            self.len = 0;
            return Some(action);
        }
        if let Some((&letter, rest)) = input.split_last()
            && rest.ends_with(BEHOLD)
            && let Some(power) = BeholdPower::from_letter(letter)
        {
            self.len = 0;
            return Some(CheatAction::Behold(Some(power)));
        }
        // The bare code only prompts, so a following letter still counts.
        if input.ends_with(BEHOLD) {
            return Some(CheatAction::Behold(None));
        }
        if let Some((first, second)) = two_digits_after(input, b"idmus") {
            self.len = 0;
            return Some(CheatAction::Music { first, second });
        }
        let (first, second) = two_digits_after(input, b"idclev")?;
        Some(CheatAction::LevelWarp { first, second })
    }
}

const BEHOLD: &[u8] = b"idbehold";

/// The two digits that end `input` right after `prefix`.
fn two_digits_after(input: &[u8], prefix: &[u8]) -> Option<(u8, u8)> {
    let digits = input.len().checked_sub(2)?;
    let start = digits.checked_sub(prefix.len())?;
    if input.get(start..digits)? != prefix {
        return None;
    }
    let first = input.get(digits)?.checked_sub(b'0')?;
    let second = input.last()?.checked_sub(b'0')?;
    (first <= 9 && second <= 9).then_some((first, second))
}

#[cfg(test)]
mod tests {
    use super::{BeholdPower, CheatAction, CheatInput};

    #[test]
    fn recognizes_idclev_digits_case_insensitively() {
        let mut input = CheatInput::default();
        let mut action = None;
        for character in "IDCLEV12".chars() {
            action = input.push(character);
        }
        assert_eq!(
            action,
            Some(CheatAction::LevelWarp { first: 1, second: 2 })
        );
    }

    #[test]
    fn recognizes_iddqd_after_other_input() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "xiddqd".chars().map(|c| input.push(c)).collect();
        assert_eq!(actions.last(), Some(&Some(CheatAction::GodMode)));
        assert!(actions.iter().rev().skip(1).all(Option::is_none));
    }

    #[test]
    fn recognizes_idfa_and_idkfa() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "idfaidkfa".chars().filter_map(|c| input.push(c)).collect();
        assert_eq!(
            actions,
            [CheatAction::AllWeapons, CheatAction::AllWeaponsAndKeys]
        );
    }

    #[test]
    fn recognizes_both_no_clipping_codes() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "idclipidspispopd".chars().filter_map(|c| input.push(c)).collect();
        assert_eq!(actions, [CheatAction::NoClipping, CheatAction::NoClipping]);
    }

    #[test]
    fn recognizes_idchoppers_and_idmypos() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "idchoppersidmypos".chars().filter_map(|c| input.push(c)).collect();
        assert_eq!(actions, [CheatAction::Choppers, CheatAction::Position]);
    }

    #[test]
    fn idbehold_prompts_then_takes_a_power_letter() {
        let mut input = CheatInput::default();
        let actions: Vec<_> = "idbeholdsidbeholdx"
            .chars()
            .filter_map(|c| input.push(c))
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
        let actions: Vec<_> =
            "idmus2xidmus35".chars().filter_map(|c| input.push(c)).collect();
        assert_eq!(actions, [CheatAction::Music { first: 3, second: 5 }]);
    }

    #[test]
    fn recognizes_iddt_beside_iddqd() {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            "iddtiddqd".chars().filter_map(|c| input.push(c)).collect();
        assert_eq!(actions, [CheatAction::AutomapReveal, CheatAction::GodMode]);
    }

    #[test]
    fn ignores_incomplete_or_non_numeric_codes() {
        let mut input = CheatInput::default();
        for character in "idclevx".chars() {
            assert_eq!(input.push(character), None);
        }
    }
}
