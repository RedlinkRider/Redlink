//! The player's movement, a tic at a time: the tic command's thrust, the
//! move, friction, falling and teleports.

use std::borrow::Borrow;
use std::f64::consts::TAU;
use std::ops::ControlFlow;

use super::position::{check_position, sector_position};
use super::{
    PLAYER_EYE_HEIGHT, PLAYER_HEIGHT, PlayerBody, PlayerCommand, PlayerVector,
    PositionCheck, TIC_RATE, add_point, slide,
};
use crate::level::{MapPoint, RuntimeLevel};
use crate::tic_command::{TicCommand, clamp_move};

/// Downward acceleration in map units per tic squared; a body that starts
/// to fall drops twice this in its first tic. Source: `GRAVITY`.
const GRAVITY: f64 = 1.0;
/// Landing faster than this squats the view. Source: `P_ZMovement`.
const SQUAT_SPEED: f64 = 8.0 * GRAVITY;
/// Most bob, in squared map units per tic, so the view rises and falls by at
/// most half of it. Source: `MAXBOB`.
const MAX_BOB: f64 = 16.0;
/// Level tics per view bob cycle. Source: `FINEANGLES / 20` per tic.
const VIEW_BOB_PERIOD_TICS: f64 = 20.0;
/// Closest the eye may come to the ceiling. Source: `P_CalcHeight`.
const VIEW_CEILING_GAP: f64 = 4.0;
/// Closest the eye may come to the floor, even where the ceiling meets it.
const VIEW_FLOOR_GAP: f64 = 1.0;
/// Maximum event-response interval; this is numerical integration, not a simulation tick.
pub(super) const MAX_ELAPSED_SECONDS: f64 = 0.25;
/// Absorbs float error when counting whole tics in an elapsed time.
const TIC_EPSILON: f64 = 1e-9;
/// Momentum a tic command adds per unit of move, in map units per tic.
/// Source: `forwardmove*2048` in `P_MovePlayer`.
pub(super) const THRUST_PER_MOVE: f64 = 2048.0 / 65536.0;
/// Most momentum along either axis, in map units per tic. Source: `MAXMOVE`.
pub(super) const MAX_MOMENTUM: f64 = 30.0;
/// What ground friction leaves of the momentum each tic. Source: `FRICTION`.
pub(super) const FRICTION: f64 = 0xE800 as f64 / 65536.0;
/// Momentum per tic above which a corpse half off a step keeps sliding.
/// Source: `FRACUNIT/4` in `P_XYMovement`.
pub(crate) const CORPSE_SLIDE_SPEED: f64 = 0.25;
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
    /// Applies player intent and advances collision simulation by elapsed seconds.
    pub fn update(
        &mut self,
        mut level: &RuntimeLevel,
        command: PlayerCommand,
        elapsed_seconds: f64,
    ) {
        self.update_observed(
            &mut level,
            command,
            elapsed_seconds,
            &mut |_, _, _| ControlFlow::Continue(()),
        );
        self.blocked_moves = slide::BlockedMoves::default();
    }

    pub(super) fn update_observed<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        command: PlayerCommand,
        elapsed_seconds: f64,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) {
        if !elapsed_seconds.is_finite()
            || !command.forward.is_finite()
            || !command.strafe.is_finite()
            || !command.yaw_delta_radians.is_finite()
            || !self.is_finite()
        {
            return;
        }
        let command =
            if self.is_alive() { command } else { PlayerCommand::default() };
        self.yaw_radians += command.yaw_delta_radians;
        self.aim_slope = aim_slope(command.pitch_radians);
        let elapsed = elapsed_seconds.clamp(0.0, MAX_ELAPSED_SECONDS);
        let accrued = self.tic_remainder + elapsed * TIC_RATE;
        let tics = (accrued + TIC_EPSILON).floor();
        self.tic_remainder = (accrued - tics).max(0.0);
        for _ in 0..tics as u32 {
            if self.tic_move(level, command, after_step).is_break() {
                break;
            }
        }
    }

    /// One tic of player movement: turn, thrust on the ground, settle the view
    /// height, move by the momentum, apply friction, then fall or land. The
    /// pause after a teleport skips only the turn and thrust.
    /// Source: `P_PlayerThink`, `P_MovePlayer`, `P_CalcHeight`,
    /// `P_XYMovement` and `P_ZMovement`.
    pub(crate) fn tic_move<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        command: PlayerCommand,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.tic_start_position = self.position;
        self.tic_start_view_z = self.view_z;
        self.tic_turn_radians = 0.0;
        let tic = if self.is_alive() {
            self.inventory.powers.advance(1);
            let mut tic = self.tic_command(command);
            if std::mem::take(&mut self.just_attacked) {
                tic = TicCommand {
                    forward_move: LUNGE_MOVE,
                    side_move: 0,
                    turn: 0,
                    ..tic
                };
            }
            if self.teleport_hold_tics > 0 {
                self.teleport_hold_tics -= 1;
            } else {
                self.tic_turn_radians = f64::from(tic.turn) / TURN_UNITS * TAU;
                self.yaw_radians += self.tic_turn_radians;
                if self.grounded {
                    self.thrust_by_command(tic);
                }
            }
            if self.grounded {
                self.settle_view_height();
            }
            tic
        } else {
            self.death_think();
            TicCommand::default()
        };
        let momentum = self.velocity.scale(1.0 / TIC_RATE);
        self.bob = (momentum.dot(momentum) / 4.0).min(MAX_BOB);
        self.velocity = PlayerVector {
            x: self
                .velocity
                .x
                .clamp(-MAX_MOMENTUM * TIC_RATE, MAX_MOMENTUM * TIC_RATE),
            y: self
                .velocity
                .y
                .clamp(-MAX_MOMENTUM * TIC_RATE, MAX_MOMENTUM * TIC_RATE),
        };
        let flow = if self.inventory.no_clipping {
            self.move_without_clipping((*level).borrow());
            ControlFlow::Continue(())
        } else if (*level).borrow().profile().flags.classic_wall_sliding {
            self.classic_xy_move(level, after_step)
        } else {
            self.advance_displacement(
                level,
                self.velocity.scale(1.0 / TIC_RATE),
                after_step,
            )
        };
        if self.grounded && !self.corpse_sliding_off_step((*level).borrow()) {
            let idle = tic.forward_move == 0 && tic.side_move == 0;
            let stop = STOP_SPEED * TIC_RATE;
            if idle
                && self.velocity.x.abs() < stop
                && self.velocity.y.abs() < stop
            {
                self.velocity = PlayerVector::ZERO;
            } else {
                self.velocity = self.velocity.scale(FRICTION);
            }
        }
        self.move_vertically((*level).borrow());
        flow
    }

    /// Whether the dead body moves fast enough, half off a step, to slide
    /// on with no friction. Source: `MF_CORPSE` in `P_XYMovement`.
    fn corpse_sliding_off_step(&self, level: &RuntimeLevel) -> bool {
        let speed = CORPSE_SLIDE_SPEED * TIC_RATE;
        if self.is_alive()
            || !level.profile().flags.corpses_slide_off_steps
            || (self.velocity.x.abs() <= speed
                && self.velocity.y.abs() <= speed)
        {
            return false;
        }
        let sector_floor = level
            .point_sector(self.position)
            .ok()
            .and_then(|sector| level.sector(sector))
            .map(|sector| sector.floor_height);
        check_position(level, self.position).is_some_and(|check| {
            sector_floor.is_some_and(|floor| floor != check.floor_z)
        })
    }

    /// Moves by the tic's momentum through walls and things, crossing no
    /// lines and touching nothing. Source: `MF_NOCLIP` in `P_TryMove`.
    fn move_without_clipping(&mut self, level: &RuntimeLevel) {
        let to = add_point(self.position, self.velocity.scale(1.0 / TIC_RATE));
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
        let bob = if self.grounded {
            let turns = f64::from(level.level_tics()) / VIEW_BOB_PERIOD_TICS;
            self.bob / 2.0 * (turns * TAU).sin()
        } else {
            0.0
        };
        self.view_z = (self.feet_z + self.view_height + bob)
            .min(bounds.ceiling_z - VIEW_CEILING_GAP)
            .max(bounds.floor_z + VIEW_FLOOR_GAP);
    }

    /// The tic command for `command`: its held keys built the classic way,
    /// plus any analog move.
    fn tic_command(&mut self, command: PlayerCommand) -> TicCommand {
        let mut tic = self.tic_builder.build(command.input);
        let analog = |amount: f64, full: f64| {
            (amount.clamp(-1.0, 1.0) * full).round() as i16
        };
        tic.forward_move = clamp_move(
            i16::from(tic.forward_move)
                + analog(command.forward, FULL_FORWARD_MOVE),
        );
        tic.side_move = clamp_move(
            i16::from(tic.side_move) + analog(command.strafe, FULL_SIDE_MOVE),
        );
        tic
    }

    fn thrust_by_command(&mut self, tic: TicCommand) {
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
        self.velocity = self.velocity.add(push);
    }

    /// Moves the body to `position`, as a teleporter does, when it fits there.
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
            player_number: self.player_number,
            position,
            feet_z: bounds.floor_z,
            velocity: PlayerVector::ZERO,
            vertical_momentum: 0.0,
            view_height: self.view_height,
            view_height_change: self.view_height_change,
            bob: self.bob,
            view_z: bounds.floor_z + self.view_height,
            yaw_radians,
            aim_slope: self.aim_slope,
            grounded: true,
            teleport_hold_tics: TELEPORT_HOLD_TICS,
            tic_remainder: self.tic_remainder,
            tic_start_position: position,
            blocked_moves: slide::BlockedMoves::default(),
            tic_start_view_z: bounds.floor_z + self.view_height,
            tic_turn_radians: 0.0,
            tic_builder: self.tic_builder,
            keys: self.keys,
            inventory: self.inventory,
            partial_suit_damage_count: self.partial_suit_damage_count,
            in_exit_sector: false,
            damage_count: self.damage_count,
            bonus_count: self.bonus_count,
            attacker: self.attacker,
            weapon: self.weapon,
            attack_held: self.attack_held,
            attack_pressed: self.attack_pressed,
            just_attacked: self.just_attacked,
        };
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
        self.position.x.is_finite()
            && self.position.y.is_finite()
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
