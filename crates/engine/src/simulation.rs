//! Gameplay operations for a running level.

use crate::{
    ExitKind, PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers, UseOutcome,
};
use crate::{KeyColor, KeyItem, KeyLock};
use redlink_definitions::GameMessage;

/// Requests produced by the gameplay step for the caller to handle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerStepOutcome {
    pub use_outcome: Option<UseOutcome>,
    pub exit_request: Option<ExitKind>,
    pub messages: Vec<GameMessage>,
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
    let mut messages = body.update_with_crossings(
        level,
        command,
        elapsed_seconds,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    let sector_exit =
        body.advance_sector_damage(level, elapsed_seconds.min(0.25));
    let use_outcome = use_requested.then(|| movers.use_line(level, body));
    if let Some(UseOutcome::Locked { lock, .. }) = use_outcome {
        messages.push(locked_door_message(lock));
    }
    let exit_request = movers
        .take_exit_request()
        .or_else(|| sector_exit.then_some(ExitKind::Normal));
    movers.advance(level, Some(body), elapsed_seconds);
    PlayerStepOutcome { use_outcome, exit_request, messages }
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
