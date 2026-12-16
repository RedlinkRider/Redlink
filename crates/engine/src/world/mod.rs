//! One running level: the level, its sector movers and its player, advanced
//! together.

use crate::{
    PlayerBody, PlayerCommand, PlayerStepOutcome, RuntimeLevel, SectorMovers,
    SimulationRate, step_player,
};

/// A running level with its sector movers and player, as Helion's `World`.
/// Running it takes one call per frame; while paused it stands still.
#[derive(Clone, Debug)]
pub struct World {
    level: RuntimeLevel,
    movers: SectorMovers,
    body: PlayerBody,
    paused: bool,
}

impl World {
    /// Runs `level` with `body` as its player, at the classic 35 tics a
    /// second.
    #[must_use]
    pub fn new(mut level: RuntimeLevel, body: PlayerBody) -> Self {
        let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        Self { level, movers, body, paused: false }
    }

    /// Advances the world by `elapsed_seconds` of play with the player's
    /// `command`. Use restarts the level for a dead player. A paused world
    /// does nothing.
    pub fn advance(
        &mut self,
        command: PlayerCommand,
        use_requested: bool,
        elapsed_seconds: f64,
    ) -> PlayerStepOutcome {
        if self.paused {
            return PlayerStepOutcome::default();
        }
        step_player(
            &mut self.level,
            &mut self.movers,
            &mut self.body,
            command,
            use_requested,
            elapsed_seconds,
        )
    }

    /// Stops or resumes play, as the original's `paused`.
    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    #[must_use]
    pub const fn level(&self) -> &RuntimeLevel {
        &self.level
    }

    #[must_use]
    pub const fn movers(&self) -> &SectorMovers {
        &self.movers
    }

    #[must_use]
    pub const fn body(&self) -> &PlayerBody {
        &self.body
    }

    pub const fn level_mut(&mut self) -> &mut RuntimeLevel {
        &mut self.level
    }

    pub const fn body_mut(&mut self) -> &mut PlayerBody {
        &mut self.body
    }

    /// All three parts at once, for tools that meet lines or move the player
    /// themselves.
    pub const fn parts_mut(
        &mut self,
    ) -> (&mut RuntimeLevel, &mut SectorMovers, &mut PlayerBody) {
        (&mut self.level, &mut self.movers, &mut self.body)
    }
}

#[cfg(test)]
mod tests;
