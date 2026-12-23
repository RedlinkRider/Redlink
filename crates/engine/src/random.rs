//! Gameplay randomness: one seeded byte stream per level.

use serde::{Deserialize, Serialize};

/// Seed of a new game, so each new game draws the same sequence.
const NEW_GAME_SEED: u64 = 0x5245_444C_494E_4B00;

/// Gameplay random bytes `0..=255`, drawn where classic `P_Random` is.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(from = "SavedRandom", into = "SavedRandom")]
pub(crate) struct GameplayRandom {
    rng: fastrand::Rng,
    /// Bytes drawn so far, kept across [`Self::restart`].
    draws: u64,
}

/// The generator in a saved game: its state is a seed that goes on with the
/// same sequence.
#[derive(Deserialize, Serialize)]
struct SavedRandom {
    seed: u64,
    draws: u64,
}

impl From<GameplayRandom> for SavedRandom {
    fn from(random: GameplayRandom) -> Self {
        Self { seed: random.rng.get_seed(), draws: random.draws }
    }
}

impl From<SavedRandom> for GameplayRandom {
    fn from(SavedRandom { seed, draws }: SavedRandom) -> Self {
        Self { rng: fastrand::Rng::with_seed(seed), draws }
    }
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

    #[test]
    fn a_saved_sequence_goes_on_the_same() {
        let mut random = GameplayRandom::new_game();
        for _ in 0..10 {
            random.byte();
        }
        let saved = serde_json::to_string(&random).unwrap();
        let mut restored: GameplayRandom =
            serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.draws(), 10);
        for _ in 0..1_000 {
            assert_eq!(restored.byte(), random.byte());
        }
    }
}
