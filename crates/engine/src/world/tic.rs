//! One tic of a world, and what it asks of the caller.

use super::World;
use crate::{
    ExitKind, MusicChange, PlayerBody, PlayerCommand, PlayerSpawnError,
    SectorMovers, TicCommand, UseOutcome,
};
use crate::{KeyColor, KeyItem, KeyLock};
use redlink_definitions::GameMessage;

/// Requests a world's tics produced for the caller to handle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TicOutcome {
    /// Set when a dead player asked to play the level again: whether the
    /// player could spawn.
    pub restart: Option<Result<(), PlayerSpawnError>>,
    /// Outcome of the use action attempted this tic, if any.
    pub use_outcome: Option<UseOutcome>,
    /// Requested level exit, reported for the caller to handle.
    pub exit_request: Option<ExitKind>,
    /// Messages produced by simulation during this tic.
    pub messages: Vec<GameMessage>,
    /// The songs that lines asked for during this tic, in order.
    pub music_changes: Vec<MusicChange>,
}

/// The mouse buttons whose double click is a use. They count for a dead
/// player too, whose command is dropped.
#[derive(Clone, Copy)]
pub(super) struct MouseButtons {
    forward: bool,
    strafe: bool,
}

impl MouseButtons {
    pub(super) const fn held_in(command: &PlayerCommand) -> Self {
        Self {
            forward: command.mouse_forward_held,
            strafe: command.mouse_strafe_held,
        }
    }
}

impl World {
    /// One tic: the player moves, collecting items and meeting lines, uses
    /// a line if asked, and then the world tic runs. `command` is none when
    /// the frame's input was not finite, and the player then stands. Use
    /// restarts the level for a dead player, in place of the tic.
    pub(super) fn run_tic(
        &mut self,
        command: Option<PlayerCommand>,
        buttons: MouseButtons,
    ) -> TicOutcome {
        let use_requested = self.take_use(buttons);
        let alive = self.body.is_alive();
        let attack = alive && self.body.attack_held();
        let restart = (use_requested && !alive).then(|| self.restart());
        if restart == Some(Ok(())) {
            return TicOutcome { restart, ..TicOutcome::default() };
        }
        let Self { level, movers, body, .. } = self;
        let mut messages =
            body.tic_with_items(level, command, |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            });
        let use_outcome =
            (use_requested && alive).then(|| movers.use_line(level, body));
        movers.tic(level, Some(body));
        messages.extend(body.collect_through_dolls(level));
        messages.extend(movers.take_refused_lock().map(locked_door_message));
        if movers.exit_resets() {
            body.lose_inventory_at_exit();
        }
        self.tic_commands.push(TicCommand {
            attack,
            use_action: use_requested && alive,
            ..body.take_tic_command()
        });
        let exit_request = movers.take_exit_request();
        let music_changes = movers.take_music_changes();
        TicOutcome {
            restart,
            use_outcome,
            exit_request,
            messages,
            music_changes,
        }
    }

    /// Whether this tic uses: asked for since the last one, or by a double
    /// click. Source: `BT_USE` in `G_BuildTiccmd`.
    fn take_use(&mut self, buttons: MouseButtons) -> bool {
        let requested = std::mem::take(&mut self.pending_use);
        if requested {
            // QUIRK: a use forgets only the forward button's clicks, as in
            // `G_BuildTiccmd`.
            self.forward_clicks.clear();
        }
        let forward = self.forward_clicks.tic(buttons.forward);
        let strafe = self.strafe_clicks.tic(buttons.strafe);
        requested || forward || strafe
    }

    /// Starts the level again with a fresh player. Source: `PST_REBORN`,
    /// `G_DoReborn`.
    fn restart(&mut self) -> Result<(), PlayerSpawnError> {
        let level = &mut self.level;
        level.start_new_game(level.skill());
        tracing::info!(skill = ?level.skill(), "level restarted");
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
