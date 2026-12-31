//! The player's movement, a tic at a time: the tic command's thrust, the
//! move, friction, falling and teleports.

use std::borrow::Borrow;
use std::f64::consts::TAU;
use std::ops::ControlFlow;

use super::{
    PLAYER_EYE_HEIGHT, PlayerBody, PlayerCommand, PlayerVector, TIC_RATE,
    add_point, slide,
};
use crate::actors::CORPSE_SLIDE_SPEED;
use crate::level::{
    Friction, MapPoint, PLAYER_HEIGHT, PositionCheck, PositionQueryInput,
    RuntimeLevel, SilentArrival, check_position, player_bounce,
    sector_position,
};
use crate::tic_command::{TicCommand, clamp_move};

/// Downward acceleration in map units per tic squared; a body that starts
/// to fall drops twice this in its first tic. Source: `GRAVITY`.
const GRAVITY: f64 = 1.0;
/// Landing faster than this squats the view. Source: `P_ZMovement`.
const SQUAT_SPEED: f64 = 8.0 * GRAVITY;
/// Momentum a tic command adds per unit of move, in map units per tic.
/// Source: `forwardmove*2048` in `P_MovePlayer`.
pub(super) const THRUST_PER_MOVE: f64 = 2048.0 / 65536.0;
/// Most momentum along either axis, in map units per tic. Source: `MAXMOVE`.
pub(super) const MAX_MOMENTUM: f64 = 30.0;
/// Momentum below this on both axes, with no move held, stops the player.
/// Source: `STOPSPEED`.
pub(super) const STOP_SPEED: f64 = 0x1000 as f64 / 65536.0;
/// Tics the player stands still after a teleport. Source: `reactiontime`.
const TELEPORT_HOLD_TICS: u8 = 18;
/// Tic command turn units in a full turn.
const TURN_UNITS: f64 = 65536.0;
/// Largest move a tic command carries, and the move of full analog input.
const FULL_FORWARD_MOVE: f64 = 50.0;
const FULL_SIDE_MOVE: f64 = 40.0;
/// Forward move of the tic after a chainsaw hit, beyond the usual limit.
/// Source: `0xc800/512` in `P_PlayerThink`.
const LUNGE_MOVE: i8 = 100;
/// The steepest view pitch shots follow, short of straight up or down.
const MAX_AIM_PITCH: f64 = 89.0 * std::f64::consts::PI / 180.0;

impl PlayerBody {
    /// Applies what a command changes every frame: the turn, the aim and the
    /// mouse strafe kept for the next tic. Returns the command the tics run
    /// with, a still one for a dead player; none for input that is not
    /// finite.
    pub(crate) fn frame_input(
        &mut self,
        command: PlayerCommand,
    ) -> Option<PlayerCommand> {
        if !command.forward.is_finite()
            || !command.strafe.is_finite()
            || !command.mouse_strafe.is_finite()
            || !command.yaw_delta_radians.is_finite()
            || !self.is_finite()
        {
            return None;
        }
        let command =
            if self.is_alive() { command } else { PlayerCommand::default() };
        self.yaw_radians += command.yaw_delta_radians;
        self.pending_mouse_strafe += command.mouse_strafe;
        self.pending_mouse_turn += command.yaw_delta_radians;
        self.aim_slope = aim_slope(command.pitch_radians);
        Some(command)
    }

    /// One tic of player movement: turn, thrust on the ground, settle the view
    /// height, move by the momentum, apply friction, then fall or land.
    /// Source: `P_PlayerThink`, `P_MovePlayer`, `P_CalcHeight`,
    /// `P_XYMovement` and `P_ZMovement`.
    pub(super) fn tic_move<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        command: PlayerCommand,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.tic_start_position = self.position;
        self.tic_start_view_z = self.view_z;
        self.tic_start_view_bob = self.view_bob;
        self.tic_turn_radians = 0.0;
        self.silent_teleport = None;
        let tic = if self.is_alive() {
            self.inventory.powers.advance(1);
            let tic = self.tic_command(command);
            self.tic_command = self.with_mouse_turn(tic);
            self.turn_and_thrust((*level).borrow(), tic);
            if self.grounded {
                self.settle_view_height();
            }
            tic
        } else {
            self.death_think();
            TicCommand::default()
        };
        self.update_bob((*level).borrow().profile());
        self.limit_momentum();
        let flow = if self.inventory.no_clipping {
            self.move_without_clipping((*level).borrow());
            ControlFlow::Continue(())
        } else if (*level).borrow().profile().flags.classic_wall_sliding {
            // QUIRK: the original's corner traces, as in `P_SlideMove`.
            // Switched by `classic_wall_sliding`.
            self.classic_xy_move(level, after_step)
        } else {
            self.advance_displacement(level, self.momentum(), after_step)
        };
        self.apply_friction((*level).borrow(), tic);
        self.move_vertically((*level).borrow());
        flow
    }

    /// Turns and, on the ground, thrusts by the tic command, except in the
    /// pause after a teleport. Source: `P_MovePlayer`.
    fn turn_and_thrust(&mut self, level: &RuntimeLevel, tic: TicCommand) {
        if self.teleport_hold_tics > 0 {
            self.teleport_hold_tics -= 1;
            return;
        }
        self.tic_turn_radians = f64::from(tic.turn) / TURN_UNITS * TAU;
        self.yaw_radians += self.tic_turn_radians;
        if self.grounded {
            self.thrust_by_command(self.friction(level), tic);
        }
    }

    /// The horizontal velocity in map units per tic. Source: `momx`, `momy`.
    pub(crate) fn momentum(&self) -> PlayerVector {
        self.velocity.scale(1.0 / TIC_RATE)
    }

    fn limit_momentum(&mut self) {
        const LIMIT: f64 = MAX_MOMENTUM * TIC_RATE;
        self.velocity = PlayerVector {
            x: self.velocity.x.clamp(-LIMIT, LIMIT),
            y: self.velocity.y.clamp(-LIMIT, LIMIT),
        };
    }

    /// Slows the body on the ground, and stops it once it is slow and no move
    /// is held. Source: `P_XYMovement`.
    fn apply_friction(&mut self, level: &RuntimeLevel, tic: TicCommand) {
        if !self.grounded || self.corpse_sliding_off_step(level) {
            return;
        }
        let stop = STOP_SPEED * TIC_RATE;
        let idle = tic.forward_move == 0 && tic.side_move == 0;
        let slow = self.velocity.x.abs() < stop && self.velocity.y.abs() < stop;
        if idle && slow {
            self.velocity = PlayerVector::ZERO;
            self.own_velocity = PlayerVector::ZERO;
        } else {
            self.velocity = self.velocity.scale(self.friction(level).kept());
            self.own_velocity =
                self.own_velocity.scale(Friction::NORMAL.kept());
        }
    }

    /// The friction of the floor the body stands on. Source: `P_GetFriction`.
    pub(super) fn friction(&self, level: &RuntimeLevel) -> Friction {
        if self.inventory.no_clipping {
            return Friction::NORMAL;
        }
        let body = PositionQueryInput::player(self.position, self.feet_z);
        level.friction_under(body)
    }

    /// Whether the dead body moves fast enough, half off a step, to slide
    /// on with no friction. Source: `MF_CORPSE` in `P_XYMovement`.
    fn corpse_sliding_off_step(&self, level: &RuntimeLevel) -> bool {
        let speed = CORPSE_SLIDE_SPEED * TIC_RATE;
        // QUIRK: as in `P_XYMovement`. Switched by `corpses_slide_off_steps`.
        if self.is_alive()
            || !level.profile().flags.corpses_slide_off_steps
            || (self.velocity.x.abs() <= speed
                && self.velocity.y.abs() <= speed)
        {
            return false;
        }
        let sector_floor =
            level.sector_at(self.position).map(|sector| sector.floor_height);
        check_position(level, self.position).is_some_and(|check| {
            sector_floor.is_some_and(|floor| floor != check.floor_z)
        })
    }

    /// Moves by the tic's momentum through walls and things, crossing no
    /// lines and touching nothing. Source: `MF_NOCLIP` in `P_TryMove`.
    fn move_without_clipping(&mut self, level: &RuntimeLevel) {
        let to = add_point(self.position, self.momentum());
        if let Some(check) = sector_position(level, to) {
            self.position = to;
            self.grounded = self.feet_z <= check.floor_z;
        }
    }

    /// One tic of vertical movement. Feet below the floor after a step up are
    /// raised to it, lowering the view by the same amount; a hard landing
    /// squats the view. Source: `P_ZMovement`.
    pub(super) fn move_vertically(&mut self, level: &RuntimeLevel) {
        let bounds = if self.inventory.no_clipping {
            sector_position(level, self.position)
        } else {
            check_position(level, self.position)
        };
        let Some(bounds) = bounds else { return };
        if self.feet_z < bounds.floor_z {
            self.view_height -= bounds.floor_z - self.feet_z;
            self.view_height_change =
                (PLAYER_EYE_HEIGHT - self.view_height) / 8.0;
        }
        self.feet_z += self.vertical_momentum;
        if self.feet_z <= bounds.floor_z {
            if self.vertical_momentum < 0.0 {
                if self.vertical_momentum < -SQUAT_SPEED {
                    self.view_height_change = self.vertical_momentum / 8.0;
                    self.grunts |= self.is_alive();
                }
                self.vertical_momentum = 0.0;
            }
            self.feet_z = bounds.floor_z;
        } else if self.vertical_momentum == 0.0 {
            self.vertical_momentum = -2.0 * GRAVITY;
        } else {
            self.vertical_momentum -= GRAVITY;
        }
        if self.feet_z + PLAYER_HEIGHT > bounds.ceiling_z {
            self.vertical_momentum = self.vertical_momentum.min(0.0);
            self.feet_z =
                (bounds.ceiling_z - PLAYER_HEIGHT).max(bounds.floor_z);
        }
        self.grounded = self.feet_z <= bounds.floor_z;
        self.update_view_z(bounds, level.level_tics());
    }

    /// `tic` with the turn of the mouse, which the view has already taken.
    fn with_mouse_turn(&mut self, tic: TicCommand) -> TicCommand {
        let mouse = std::mem::take(&mut self.pending_mouse_turn);
        let turn = (mouse / TAU * TURN_UNITS).round() as i16;
        TicCommand { turn: tic.turn.saturating_add(turn), ..tic }
    }

    /// What the player did in the tic that just ran.
    pub(crate) fn take_tic_command(&mut self) -> TicCommand {
        std::mem::take(&mut self.tic_command)
    }

    /// The tic command for `command`: its held keys built the classic way,
    /// plus any analog move. After a chainsaw hit, a straight lunge instead.
    fn tic_command(&mut self, command: PlayerCommand) -> TicCommand {
        let mut tic = self.tic_builder.build(command.input);
        let analog = |amount: f64, full: f64| {
            (amount.clamp(-1.0, 1.0) * full).round() as i16
        };
        tic.forward_move = clamp_move(
            i16::from(tic.forward_move)
                + analog(command.forward, FULL_FORWARD_MOVE),
        );
        let side =
            i16::from(tic.side_move) + analog(command.strafe, FULL_SIDE_MOVE);
        let mouse =
            std::mem::take(&mut self.pending_mouse_strafe).round() as i16;
        tic.side_move = clamp_move(side.saturating_add(mouse));
        if std::mem::take(&mut self.just_attacked) {
            tic.forward_move = LUNGE_MOVE;
            tic.side_move = 0;
            tic.turn = 0;
        }
        tic
    }

    /// Takes the velocity a wall leaves the body. The player's own part of it
    /// is no faster along either axis. Source: MBF's `P_SlideMove`.
    pub(super) fn slide_at(&mut self, velocity: PlayerVector) {
        let limit = |own: f64, left: f64| {
            if own.abs() > left.abs() { left } else { own }
        };
        self.velocity = velocity;
        self.own_velocity = PlayerVector {
            x: limit(self.own_velocity.x, velocity.x),
            y: limit(self.own_velocity.y, velocity.y),
        };
    }

    /// Bounces off the wall that runs `along`, with a grunt, if the body
    /// stands on ice and `momentum` per tic hits it hard. Returns the
    /// momentum left. Source: `P_HitSlideLine`.
    pub(super) fn bounce_on_ice(
        &mut self,
        level: &RuntimeLevel,
        momentum: PlayerVector,
        along: PlayerVector,
    ) -> Option<PlayerVector> {
        if !self.friction(level).is_ice() {
            return None;
        }
        let PlayerVector { x, y } = momentum;
        let [x, y] = player_bounce([x, y], [along.x, along.y])?;
        self.grunts = true;
        Some(PlayerVector { x, y })
    }

    /// Adds the thrust of the tic command, less of it on ice and in mud. The
    /// view bobs by the effort: on ice as elsewhere, and less in mud, where
    /// the player gets nowhere. Source: `P_MovePlayer`.
    fn thrust_by_command(&mut self, floor: Friction, tic: TicCommand) {
        let forward = PlayerVector {
            x: self.yaw_radians.cos(),
            y: self.yaw_radians.sin(),
        };
        // Map coordinates are counter-clockwise positive, so the body's
        // right-hand side is its forward direction rotated clockwise.
        let right = PlayerVector { x: forward.y, y: -forward.x };
        let push = forward
            .scale(f64::from(tic.forward_move))
            .add(right.scale(f64::from(tic.side_move)))
            .scale(THRUST_PER_MOVE * TIC_RATE);
        let PlayerVector { x, y } = self.momentum();
        let thrust = floor.thrust([x, y]);
        let effort = if floor.is_ice() { 1.0 } else { thrust };
        self.velocity = self.velocity.add(push.scale(thrust));
        self.own_velocity = self.own_velocity.add(push.scale(effort));
    }

    /// Moves the body to `position`, as a teleporter does, when it fits there.
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::{MapPoint, PlayerBody};
    ///
    /// let level = room::level()?;
    /// let mut player = PlayerBody::spawn(&level)?;
    /// let corner = MapPoint { x: 100.0, y: 100.0 };
    /// assert!(player.teleport_to(&level, corner, 90));
    /// // Half inside the wall is no room to stand.
    /// let wall = MapPoint { x: 0.0, y: 128.0 };
    /// assert!(!player.teleport_to(&level, wall, 90));
    /// assert_eq!(player.position(), corner);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn teleport_to(
        &mut self,
        level: &RuntimeLevel,
        position: MapPoint,
        angle_degrees: u16,
    ) -> bool {
        let Some(bounds) = check_position(level, position) else {
            return false;
        };
        if !bounds.fits() || bounds.ceiling_z - bounds.floor_z < PLAYER_HEIGHT {
            return false;
        }
        // Classic map things round the yaw down to a multiple of 45 degrees.
        let yaw_radians = f64::from(angle_degrees / 45 * 45).to_radians();
        *self = Self {
            position,
            feet_z: bounds.floor_z,
            velocity: PlayerVector::ZERO,
            own_velocity: PlayerVector::ZERO,
            vertical_momentum: 0.0,
            view_z: bounds.floor_z + self.view_height,
            view_bob: 0.0,
            yaw_radians,
            grounded: true,
            teleport_hold_tics: TELEPORT_HOLD_TICS,
            tic_start_position: position,
            blocked_moves: slide::BlockedMoves::default(),
            silent_teleport: None,
            tic_start_view_z: bounds.floor_z + self.view_height,
            tic_start_view_bob: 0.0,
            tic_turn_radians: 0.0,
            in_exit_sector: false,
            absolute_god_mode: false,
            ..*self
        };
        true
    }

    /// Moves the body as a silent teleport does, whether or not it fits: it
    /// keeps its height above the floor, its view and its speed, turned as
    /// `arrival` asks. Returns whether it moved. Source: Boom's
    /// `EV_SilentTeleport`.
    pub(crate) fn teleport_silently(
        &mut self,
        level: &RuntimeLevel,
        arrival: SilentArrival,
    ) -> bool {
        let Some(bounds) = check_position(level, self.position) else {
            return false;
        };
        let [x, y] = arrival.turned([self.velocity.x, self.velocity.y]);
        let rise = arrival.floor_z - bounds.floor_z;
        self.velocity = PlayerVector { x, y };
        let [x, y] = arrival.turned([self.own_velocity.x, self.own_velocity.y]);
        self.own_velocity = PlayerVector { x, y };
        self.yaw_radians += arrival.turn_radians;
        self.tic_start_position =
            arrival.drawn_start(self.position, self.tic_start_position);
        self.position = arrival.position;
        self.silent_teleport = Some(arrival);
        self.feet_z += rise;
        self.view_z += rise;
        self.tic_start_view_z += rise;
        self.blocked_moves = slide::BlockedMoves::default();
        true
    }

    /// Adds a push of classic momentum, in map units per tic, to the
    /// body's velocity.
    pub(crate) fn thrust(&mut self, [x, y]: [f64; 2]) {
        self.velocity = self
            .velocity
            .add(PlayerVector { x: x * TIC_RATE, y: y * TIC_RATE });
    }

    /// Sets the body's upward momentum to `rise` map units per tic.
    pub(crate) fn launch(&mut self, rise: f64) {
        self.vertical_momentum = rise;
        self.grounded = false;
    }

    /// Updates feet, and the eye with them, after an accepted change to the
    /// effective floor.
    pub(crate) fn follow_floor(
        &mut self,
        previous: f64,
        opening: PositionCheck,
    ) {
        let feet_z = self.feet_z;
        if (self.grounded && self.feet_z <= previous)
            || self.feet_z <= opening.floor_z
        {
            self.feet_z = opening.floor_z;
            self.vertical_momentum = 0.0;
            self.grounded = true;
        } else if self.feet_z + PLAYER_HEIGHT > opening.ceiling_z {
            self.feet_z =
                (opening.ceiling_z - PLAYER_HEIGHT).max(opening.floor_z);
            self.vertical_momentum = self.vertical_momentum.min(0.0);
        }
        self.view_z += self.feet_z - feet_z;
    }

    pub(super) fn is_finite(self) -> bool {
        self.position.is_finite()
            && self.feet_z.is_finite()
            && self.velocity.finite()
            && self.vertical_momentum.is_finite()
            && self.yaw_radians.is_finite()
    }
}

/// The slope along a view pitched `pitch_radians`, level when the pitch is
/// not a finite angle short of straight up or down.
fn aim_slope(pitch_radians: f64) -> f64 {
    if pitch_radians.is_finite() && pitch_radians.abs() < MAX_AIM_PITCH {
        pitch_radians.tan()
    } else {
        0.0
    }
}
