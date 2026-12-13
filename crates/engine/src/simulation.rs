//! Gameplay operations for a running level.

use crate::{
    ExitKind, PlayerBody, PlayerCommand, PlayerSpawnError, RuntimeLevel,
    SectorMovers, UseOutcome,
};
use crate::{KeyColor, KeyItem, KeyLock};
use redlink_definitions::GameMessage;

/// Requests produced by the gameplay step for the caller to handle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PlayerStepOutcome {
    /// Set when a dead player asked to play the level again: whether the
    /// player could spawn.
    pub restart: Option<Result<(), PlayerSpawnError>>,
    pub use_outcome: Option<UseOutcome>,
    pub exit_request: Option<ExitKind>,
    pub messages: Vec<GameMessage>,
}

/// Advances player movement and line crossings, handles use, and then
/// advances the fixed step sector movers. Crossing effects can change the
/// world or interrupt movement before the next collision substep.
///
/// Use restarts the level for a dead player, in place of the step.
pub fn step_player(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    command: PlayerCommand,
    use_requested: bool,
    elapsed_seconds: f64,
) -> PlayerStepOutcome {
    let alive = body.is_alive();
    let restart =
        (use_requested && !alive).then(|| restart_level(level, movers, body));
    if restart == Some(Ok(())) {
        return PlayerStepOutcome { restart, ..PlayerStepOutcome::default() };
    }
    let mut messages = body.update_with_crossings(
        level,
        command,
        elapsed_seconds,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    let use_outcome =
        (use_requested && alive).then(|| movers.use_line(level, body));
    if let Some(UseOutcome::Locked { lock, .. }) = use_outcome {
        messages.push(locked_door_message(lock));
    }
    movers.advance(level, Some(body), elapsed_seconds);
    let exit_request = movers.take_exit_request();
    PlayerStepOutcome { restart, use_outcome, exit_request, messages }
}

/// Starts the level again with a fresh player. Source: `PST_REBORN`,
/// `G_DoReborn`.
fn restart_level(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
) -> Result<(), PlayerSpawnError> {
    level.start_new_game(level.skill());
    *movers = SectorMovers::new(level, movers.rate());
    *body = PlayerBody::spawn_for_player(level, body.player_number())?;
    Ok(())
}

fn locked_door_message(lock: KeyLock) -> GameMessage {
    match lock {
        KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card } => {
            GameMessage::NeedBlueCard
        }
        KeyLock::Color { color: KeyColor::Red, item: KeyItem::Card } => {
            GameMessage::NeedRedCard
        }
        KeyLock::Color { color: KeyColor::Yellow, item: KeyItem::Card } => {
            GameMessage::NeedYellowCard
        }
        KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Skull } => {
            GameMessage::NeedBlueSkull
        }
        KeyLock::Color { color: KeyColor::Red, item: KeyItem::Skull } => {
            GameMessage::NeedRedSkull
        }
        KeyLock::Color { color: KeyColor::Yellow, item: KeyItem::Skull } => {
            GameMessage::NeedYellowSkull
        }
        KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Either } => {
            GameMessage::NeedBlueKey
        }
        KeyLock::Color { color: KeyColor::Red, item: KeyItem::Either } => {
            GameMessage::NeedRedKey
        }
        KeyLock::Color { color: KeyColor::Yellow, item: KeyItem::Either } => {
            GameMessage::NeedYellowKey
        }
        KeyLock::Any => GameMessage::NeedAnyKey,
        KeyLock::All { by_color: true } => GameMessage::NeedThreeKeys,
        KeyLock::All { by_color: false } => GameMessage::NeedSixKeys,
    }
}

#[cfg(test)]
mod tests;
