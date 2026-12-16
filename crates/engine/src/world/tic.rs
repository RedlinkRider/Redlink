//! One tic of a world, and what it asks of the caller.

use super::World;
use crate::{
    ExitKind, PlayerBody, PlayerCommand, PlayerSpawnError, SectorMovers,
    UseOutcome,
};
use crate::{KeyColor, KeyItem, KeyLock};
use redlink_definitions::GameMessage;

/// Requests a world's tics produced for the caller to handle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PlayerStepOutcome {
    /// Set when a dead player asked to play the level again: whether the
    /// player could spawn.
    pub restart: Option<Result<(), PlayerSpawnError>>,
    pub use_outcome: Option<UseOutcome>,
    pub exit_request: Option<ExitKind>,
    pub messages: Vec<GameMessage>,
}

impl World {
    /// One tic: the player moves, collecting items and meeting lines, uses
    /// a line if asked, and then the world tic runs. `command` is none when
    /// the frame's input was not finite, and the player then stands. Use
    /// restarts the level for a dead player, in place of the tic.
    pub(super) fn run_tic(
        &mut self,
        command: Option<PlayerCommand>,
    ) -> PlayerStepOutcome {
        let use_requested = std::mem::take(&mut self.pending_use);
        let alive = self.body.is_alive();
        let restart = (use_requested && !alive).then(|| self.restart());
        if restart == Some(Ok(())) {
            return PlayerStepOutcome {
                restart,
                ..PlayerStepOutcome::default()
            };
        }
        let Self { level, movers, body, .. } = self;
        let mut messages =
            body.tic_with_items(level, command, |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            });
        let use_outcome =
            (use_requested && alive).then(|| movers.use_line(level, body));
        if let Some(UseOutcome::Locked { lock, .. }) = use_outcome {
            messages.push(locked_door_message(lock));
        }
        movers.tic(level, Some(body));
        let exit_request = movers.take_exit_request();
        PlayerStepOutcome { restart, use_outcome, exit_request, messages }
    }

    /// Starts the level again with a fresh player. Source: `PST_REBORN`,
    /// `G_DoReborn`.
    fn restart(&mut self) -> Result<(), PlayerSpawnError> {
        let level = &mut self.level;
        level.start_new_game(level.skill());
        self.movers = SectorMovers::new(level, self.movers.rate());
        self.body =
            PlayerBody::spawn_for_player(level, self.body.player_number())?;
        Ok(())
    }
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
