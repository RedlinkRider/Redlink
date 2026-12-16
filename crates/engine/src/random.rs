//! Gameplay randomness: one seeded byte stream per level.

/// Seed of a new game, so each new game draws the same sequence.
const NEW_GAME_SEED: u64 = 0x5245_444C_494E_4B00;

/// Gameplay random bytes `0..=255`, drawn where classic `P_Random` is.
#[derive(Clone, Debug)]
pub(crate) struct GameplayRandom {
    rng: fastrand::Rng,
    /// Bytes drawn so far, kept across [`Self::restart`].
    draws: u64,
}

impl GameplayRandom {
    pub(crate) const fn new_game() -> Self {
        Self { rng: fastrand::Rng::with_seed(NEW_GAME_SEED), draws: 0 }
    }

    /// Starts the sequence of a new game again, keeping the draw count.
    pub(crate) const fn restart(&mut self) {
        self.rng = fastrand::Rng::with_seed(NEW_GAME_SEED);
    }

    pub(crate) fn byte(&mut self) -> u8 {
        self.draws += 1;
        self.rng.u8(..)
    }

    pub(crate) const fn draws(&self) -> u64 {
        self.draws
    }

    /// A damage factor from 1 to 8, as in `(P_Random() % 8) + 1`.
    pub(crate) fn one_to_eight(&mut self) -> u16 {
        u16::from(self.byte() % 8) + 1
    }

    /// The first of two bytes minus the second, as in `P_Random() - P_Random()`.
    pub(crate) fn difference(&mut self) -> f64 {
        let first = f64::from(self.byte());
        let second = f64::from(self.byte());
        first - second
    }
}

#[cfg(test)]
mod tests {
    use super::GameplayRandom;

    #[test]
    fn new_games_repeat_the_sequence_and_cover_every_byte() {
        let mut first = GameplayRandom::new_game();
        let mut second = GameplayRandom::new_game();
        let mut seen = [false; 256];
        for _ in 0..4096 {
            let byte = first.byte();
            assert_eq!(byte, second.byte());
            seen[usize::from(byte)] = true;
        }
        assert!(seen.iter().all(|&seen| seen));
    }

    #[test]
    fn a_restart_repeats_the_sequence_and_keeps_counting() {
        let mut random = GameplayRandom::new_game();
        let first = random.byte();
        random.restart();
        assert_eq!(random.byte(), first);
        assert_eq!(random.draws(), 2);
    }
}
