//! Input sequence recognition for classic Doom cheat codes.

/// A cheat action recognized from gameplay key input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheatAction {
    /// Warp using the two digits following `IDCLEV`.
    LevelWarp { first: u8, second: u8 },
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
    /// The next automap stage with `IDDT`: every line, then things too.
    AutomapReveal,
}

/// Recognizes cheat sequences from individual ASCII key presses.
#[derive(Clone, Debug, Default)]
pub struct CheatInput {
    recent: [u8; 10],
    len: usize,
}

impl CheatAction {
    /// Whether the original's executables refuse it on Nightmare, as the
    /// `nightmare_refuses_cheats` flag follows. Only the level warp and the
    /// map cheat are always allowed.
    #[must_use]
    pub const fn refused_on_nightmare(self) -> bool {
        !matches!(self, Self::LevelWarp { .. } | Self::AutomapReveal)
    }
}

impl CheatInput {
    /// Adds one typed character and returns a completed cheat, if any.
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
        let prefix = b"idclev";
        let prefix_start = input.len().checked_sub(8)?;
        let prefix_end = input.len().checked_sub(2)?;
        if input.get(prefix_start..prefix_end) != Some(prefix) {
            return None;
        }
        let first =
            input.get(input.len().checked_sub(2)?)?.checked_sub(b'0')?;
        let second = input.last()?.checked_sub(b'0')?;
        (first <= 9 && second <= 9)
            .then_some(CheatAction::LevelWarp { first, second })
    }
}

#[cfg(test)]
mod tests {
    use super::{CheatAction, CheatInput};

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
