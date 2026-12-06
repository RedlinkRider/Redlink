//! Gameplay operations for a running level.

use crate::{
    ExitKind, PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers, UseOutcome,
};

/// Requests produced by the gameplay step for the caller to handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerStepOutcome {
    pub use_outcome: Option<UseOutcome>,
    pub exit_request: Option<ExitKind>,
}

/// Advances player movement and line crossings, handles use, and then
/// advances the fixed step sector movers. Crossing effects can change the
/// world or interrupt movement before the next collision substep.
pub fn step_player(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    command: PlayerCommand,
    use_requested: bool,
    elapsed_seconds: f64,
) -> PlayerStepOutcome {
    body.update_with_crossings(
        level,
        command,
        elapsed_seconds,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    let sector_exit =
        body.advance_sector_damage(level, elapsed_seconds.min(0.25));
    let use_outcome = use_requested.then(|| movers.use_line(level, body));
    let exit_request = movers
        .take_exit_request()
        .or_else(|| sector_exit.then_some(ExitKind::Normal));
    movers.advance(level, Some(body), elapsed_seconds);
    PlayerStepOutcome { use_outcome, exit_request }
}
