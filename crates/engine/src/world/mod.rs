//! One running level: the level, its sector movers and its player, advanced
//! together.

mod saved;
mod tic;
mod world_tic;

pub use saved::SavedWorld;
pub use tic::TicOutcome;

use tic::MouseButtons;

use crate::tic_command::DoubleClick;
use crate::{
    MapPoint, PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers,
    SimulationRate, TicCommand,
};

/// A running level with its sector movers and player, as Helion's `World`.
/// Each tic moves the player and then runs the world tic, as the original's
/// `P_Ticker`; while paused it stands still.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{DoorPhase, MapPoint, PlayerCommand, UseOutcome};
///
/// let mut world = room::world()?;
/// assert!(world.teleport_player(MapPoint { x: 100.0, y: 0.0 }, 0));
/// let used = world.tick(PlayerCommand::default(), true).use_outcome;
/// let Some(UseOutcome::DoorStarted { line: 2, sector }) = used else {
///     return Err("no door in reach".into());
/// };
/// assert_eq!(world.movers().door_phase(sector), Some(DoorPhase::Opening));
///
/// // Play the sounds after each tic, or they are lost.
/// let sounds: Vec<_> = world.level_mut().take_sound_events().collect();
/// for sound in sounds {
///     let place = world.level().sound_origin_position(sound.origin);
///     println!("{:?} at {place:?}", sound.effect);
/// }
///
/// let (position, eye_z, yaw) = world.view_pose(1.0);
/// assert_eq!((position, yaw), (world.body().position(), 0.0));
/// println!("the eye is at height {eye_z}");
///
/// world.set_paused(true);
/// assert!(world.is_paused());
/// let tics = world.movers().level_tics();
/// world.tick(PlayerCommand::default(), false);
/// assert_eq!(world.movers().level_tics(), tics);
///
/// let level = world.into_level();
/// assert!(level.sector(sector).is_some_and(|door| door.ceiling_height > 0.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct World {
    level: RuntimeLevel,
    movers: SectorMovers,
    body: PlayerBody,
    paused: bool,
    /// A use asked for since the last tic, kept for the next one.
    pending_use: bool,
    /// Clicks of the forward and the strafe mouse button.
    forward_clicks: DoubleClick,
    strafe_clicks: DoubleClick,
    /// What the player did in each tic of the last advance. Kept here, so
    /// that a tic needs no new list.
    tic_commands: Vec<TicCommand>,
}

impl World {
    /// Runs `level` with `body` as its player, at the classic 35 tics a second.
    /// See the [example](crate).
    #[must_use]
    pub fn new(mut level: RuntimeLevel, body: PlayerBody) -> Self {
        let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        Self {
            level,
            movers,
            body,
            paused: false,
            pending_use: false,
            forward_clicks: DoubleClick::default(),
            strafe_clicks: DoubleClick::default(),
            tic_commands: Vec::new(),
        }
    }

    /// Advances the world by the whole tics that fit in `elapsed_seconds`
    /// and the time left over from earlier frames. The player turns and aims
    /// at once; each tic then moves the player with `command` and runs the
    /// world tic. A use waits for the next tic and restarts the level for a
    /// dead player. A double click of a mouse button in `command` is a use
    /// too. A tic that restarts the level or asks to exit ends the frame. A
    /// paused world does nothing.
    ///
    /// The clock accepts at most 0.25 seconds per call. Nonpositive or
    /// non-finite times add no tics. Finite times still apply frame input,
    /// and a use request can remain pending even when no tic runs.
    /// See the [crate example](crate) for a frame loop.
    pub fn advance(
        &mut self,
        command: PlayerCommand,
        use_requested: bool,
        elapsed_seconds: f64,
    ) -> TicOutcome {
        if self.paused {
            return TicOutcome::default();
        }
        self.tic_commands.clear();
        self.pending_use |= use_requested;
        let buttons = MouseButtons::held_in(&command);
        let command = if elapsed_seconds.is_finite() {
            self.body.frame_input(command)
        } else {
            None
        };
        let mut outcome = TicOutcome::default();
        for _ in 0..self.movers.due_tics(elapsed_seconds) {
            let tic = self.run_tic(command, buttons);
            outcome.restart = outcome.restart.or(tic.restart);
            outcome.use_outcome = outcome.use_outcome.or(tic.use_outcome);
            outcome.exit_request = outcome.exit_request.or(tic.exit_request);
            outcome.messages.extend(tic.messages);
            outcome.music_changes.extend(tic.music_changes);
            // As `G_Ticker`, which handles the exit before another tic.
            if outcome.restart == Some(Ok(())) || outcome.exit_request.is_some()
            {
                break;
            }
        }
        outcome
    }

    /// Runs exactly one tic with the player's `command`, as [`Self::advance`]
    /// runs each. A paused world does nothing.
    ///
    /// ```
    /// use redlink_engine::{PlayerCommand, PlayerSpawnError, World};
    ///
    /// fn step(world: &mut World, use_pressed: bool) -> Result<(), PlayerSpawnError> {
    ///     let outcome = world.tick(PlayerCommand::default(), use_pressed);
    ///     if let Some(restart) = outcome.restart {
    ///         restart?;
    ///     }
    ///     let game = world.level().definitions();
    ///     for message in outcome.messages {
    ///         println!("{}", message.text(game));
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn tick(
        &mut self,
        command: PlayerCommand,
        use_requested: bool,
    ) -> TicOutcome {
        if self.paused {
            return TicOutcome::default();
        }
        self.tic_commands.clear();
        self.pending_use |= use_requested;
        let buttons = MouseButtons::held_in(&command);
        let command = self.body.frame_input(command);
        self.run_tic(command, buttons)
    }

    /// What the player did in each tic of the last [`Self::advance`] or
    /// [`Self::tick`], in order; nothing while the world is paused.
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::PlayerCommand;
    ///
    /// let mut world = room::world()?;
    /// world.tick(PlayerCommand::default(), true);
    /// assert!(world.tic_commands()[0].use_action);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn tic_commands(&self) -> &[TicCommand] {
        if self.paused { &[] } else { &self.tic_commands }
    }

    /// Runs one diagnostic tic without player input, movement or pickup checks.
    ///
    /// Weapons, sector damage, actors and movers still run, and movers can
    /// carry the player. A paused world does nothing. Use [`Self::tick`] for
    /// gameplay and compatibility checks, including play with no input.
    /// See the [example](Self::use_line).
    pub fn tick_without_player_movement(&mut self) {
        if !self.paused {
            self.movers.tic(&mut self.level, Some(&mut self.body));
        }
    }

    /// Runs a diagnostic use trace from the player's current position.
    ///
    /// This and the operations below try a line's action without playing up
    /// to it:
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::{LineActivator, LineCrossing, UseOutcome};
    ///
    /// let mut world = room::world()?;
    /// // The door is out of reach from the player start, but opens by its number.
    /// assert_eq!(world.use_line(), UseOutcome::Nothing);
    /// let opened = world.use_line_from_front(2);
    /// assert!(matches!(opened, UseOutcome::DoorStarted { line: 2, .. }));
    /// world.tick_without_player_movement();
    ///
    /// // It is no line to shoot or to walk over.
    /// assert!(!world.shoot_line(2, LineActivator::Player));
    /// let crossing = LineCrossing { line: 2, from_front: true };
    /// world.cross_line(crossing);
    /// assert!(world.cross_player_line(crossing).is_continue());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn use_line(&mut self) -> crate::UseOutcome {
        self.movers.use_line(&mut self.level, &mut self.body)
    }

    /// Activates a line from the front without tracing from the player.
    /// See the [example](Self::use_line).
    pub fn use_line_from_front(&mut self, line: usize) -> crate::UseOutcome {
        self.movers.use_line_from_front(&mut self.level, line, &mut self.body)
    }

    /// Applies a diagnostic hitscan impact from the front at the given linedef
    /// index. Returns
    /// whether the special accepted the impact.
    /// See the [example](Self::use_line).
    pub fn shoot_line(
        &mut self,
        line: usize,
        shooter: crate::LineActivator,
    ) -> bool {
        let player = match shooter {
            crate::LineActivator::Player => Some(&self.body),
            crate::LineActivator::Monster => None,
        };
        let shot = crate::LineCrossing::at_front(line);
        self.movers.shoot_line(&mut self.level, shot, player)
    }

    /// Applies a player crossing without moving or teleporting the body.
    /// See the [example](Self::use_line).
    pub fn cross_line(&mut self, crossing: crate::LineCrossing) {
        let player = Some(&self.body);
        self.movers.cross_line_by(&mut self.level, crossing, player);
    }

    /// Applies an accepted crossing to the current player, including teleports.
    /// Returns `Break` if a teleport or pending exit ends movement.
    /// See the [example](Self::use_line).
    pub fn cross_player_line(
        &mut self,
        crossing: crate::LineCrossing,
    ) -> std::ops::ControlFlow<()> {
        self.movers.cross_player_line(&mut self.level, &mut self.body, crossing)
    }

    /// Returns the runtime level with its current geometry and actors.
    /// See the [example](Self).
    #[must_use]
    pub fn into_level(self) -> RuntimeLevel {
        self.level
    }

    /// Stops or resumes play, retaining the fractional time and pending use.
    /// See the [example](Self).
    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    #[must_use]
    /// Whether the caller has paused simulation. See the [example](Self).
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    #[must_use]
    /// Level geometry, things and actors after the last simulation step.
    /// See the [example](Self).
    pub const fn level(&self) -> &RuntimeLevel {
        &self.level
    }

    #[must_use]
    /// Sector movers and their current simulation state.
    /// See the [example](Self).
    pub const fn movers(&self) -> &SectorMovers {
        &self.movers
    }

    #[must_use]
    /// The player body and its current movement state. See the [example](Self).
    pub const fn body(&self) -> &PlayerBody {
        &self.body
    }

    /// Mutably borrows the runtime level for gameplay updates.
    /// See the [example](Self).
    pub const fn level_mut(&mut self) -> &mut RuntimeLevel {
        &mut self.level
    }

    /// Mutably borrows the player body for gameplay updates.
    /// See the [example](RuntimeLevel::thing_collected).
    pub const fn body_mut(&mut self) -> &mut PlayerBody {
        &mut self.body
    }

    /// The player's position, eye height and yaw to draw now, between the last
    /// two tics of the world's clock, with the view's bob scaled by `bob`.
    /// See the [example](Self).
    #[must_use]
    pub fn view_pose(&self, bob: f64) -> (MapPoint, f64, f64) {
        self.body.view_pose_with_bob(bob, self.movers.interpolation_alpha())
    }

    /// Repositions the player for a diagnostic if the body fits. The angle is
    /// in map degrees and rounds down to a multiple of 45. Returns false
    /// without moving the player when the position is blocked.
    /// See the [example](Self).
    pub fn teleport_player(
        &mut self,
        position: MapPoint,
        angle_degrees: u16,
    ) -> bool {
        self.body.teleport_to(&self.level, position, angle_degrees)
    }

    #[cfg(test)]
    pub(crate) const fn parts_mut(
        &mut self,
    ) -> (&mut RuntimeLevel, &mut SectorMovers, &mut PlayerBody) {
        (&mut self.level, &mut self.movers, &mut self.body)
    }
}

#[cfg(test)]
pub(crate) mod tests;
