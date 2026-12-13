//! Player-body movement and collision against a runtime map.

use std::borrow::Borrow;
use std::f64::consts::TAU;
use std::ops::ControlFlow;

use crate::level::{DoomPlayerNumber, MapPoint, RuntimeLevel};
use crate::random::GameplayRandom;
use crate::tic_command::{TicCommand, TicCommandBuilder, TicInput, clamp_move};

use crate::specials::{
    KeyColor, KeyItem, KeyLock, SectorDamage, SuitProtection,
};

mod interactions;
mod inventory;
mod position;
mod slide;
mod trace;
mod weapon;

pub use inventory::{AmmoType, PlayerInventory, PlayerPowers, WeaponType};
pub(crate) use position::overlapping_solid_thing;
pub use position::{
    PositionBlockReason, PositionCheck, PositionQueryInput,
    PositionQueryResult, check_position, query_position,
};
use position::{
    blocking_actor_normal, blocking_thing_normal, box_segment_contact,
    sector_position, square_normal,
};
pub use trace::{ActorTraceHit, ActorTracePoint, trace_actors};
pub(crate) use trace::{segment_box_fractions, segment_cylinder_fraction};
use weapon::WeaponInput;
pub use weapon::{PlayerWeapon, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack};

/// Radius of the classic player collision cylinder.
pub const PLAYER_RADIUS: f64 = 16.0;
/// Height of the classic player collision cylinder.
pub const PLAYER_HEIGHT: f64 = 56.0;
/// Standing eye height above the player's feet, below the top of the body
/// so the view stays clear of a ceiling the body only just fits under.
pub const PLAYER_EYE_HEIGHT: f64 = 41.0;
/// Highest ledge the player can walk up.
pub const MAX_STEP_HEIGHT: f64 = 24.0;

/// Most damage the pain flash remembers. Source: `100` in `P_DamageMobj`.
const MAX_DAMAGE_COUNT: u8 = 100;

/// Downward acceleration in map units per tic squared; a body that starts
/// to fall drops twice this in its first tic. Source: `GRAVITY`.
const GRAVITY: f64 = 1.0;
/// Landing faster than this squats the view. Source: `P_ZMovement`.
const SQUAT_SPEED: f64 = 8.0 * GRAVITY;
/// Lowest the view height recovers from, half the standing height.
const MIN_VIEW_HEIGHT: f64 = PLAYER_EYE_HEIGHT / 2.0;
/// Speed-up per tic of the view height's recovery. Source: `P_CalcHeight`.
const VIEW_HEIGHT_RECOVERY: f64 = 0.25;
/// Most bob, in squared map units per tic, so the view rises and falls by at
/// most half of it. Source: `MAXBOB`.
const MAX_BOB: f64 = 16.0;
/// Level tics per view bob cycle. Source: `FINEANGLES / 20` per tic.
const VIEW_BOB_PERIOD_TICS: f64 = 20.0;
/// Closest the eye may come to the ceiling. Source: `P_CalcHeight`.
const VIEW_CEILING_GAP: f64 = 4.0;
/// Closest the eye may come to the floor, even where the ceiling meets it.
const VIEW_FLOOR_GAP: f64 = 1.0;
/// View height a dead player's view sinks to. Source: `P_DeathThink`.
const DEAD_VIEW_HEIGHT: f64 = 6.0;
/// Turn per tic of a dead player toward the killer. Source: `ANG5`.
const DEATH_TURN_RADIANS: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// Level tics between hits from a damaging floor. Source: `leveltime & 0x1f`.
const SECTOR_DAMAGE_TICS: u32 = 32;
/// Pickup flash added per item. Source: `BONUSADD`.
const BONUS_ADD: u8 = 6;
/// The red palettes, from PLAYPAL 1. Source: `STARTREDPALS`, `NUMREDPALS`.
const FIRST_RED_PALETTE: u8 = 1;
const RED_PALETTES: u8 = 8;
/// The gold palettes, from PLAYPAL 9. Source: `STARTBONUSPALS`.
const FIRST_BONUS_PALETTE: u8 = 9;
const BONUS_PALETTES: u8 = 4;
/// The radiation suit's green palette. Source: `RADIATIONPAL`.
const RADIATION_PALETTE: u8 = 13;
/// Red count a fresh berserk shows, fading by one every 64 tics.
const BERSERK_FADE_START: u16 = 12;
const BERSERK_FADE_SHIFT: u32 = 6;
/// Power tics left below which its palette or colormap blinks. Source:
/// `4*32`.
const POWER_WARNING_TICS: u16 = 4 * 32;
/// The blink of a running-out power: on for 8 tics in 16.
const POWER_BLINK_TICS: u16 = 8;
/// The COLORMAP rows of invulnerability, the inverse greys, and of light
/// amplification, the brightest but one. Source: `INVERSECOLORMAP`.
const INVERSE_COLORMAP: u8 = 32;
const LIGHT_AMPLIFICATION_COLORMAP: u8 = 1;

/// The smallest nonzero fixed-point view height change.
const FRACTION_UNIT: f64 = 1.0 / 65536.0;
const MAX_SUBSTEP_DISTANCE: f64 = 0.5;
const MAX_SUBSTEPS: u32 = 128;
/// Constraints one displacement substep may slide along before stopping.
const MAX_SLIDE_PASSES: usize = 4;
/// Maximum event-response interval; this is numerical integration, not a simulation tick.
const MAX_ELAPSED_SECONDS: f64 = 0.25;
const TIC_RATE: f64 = 35.0;
/// Absorbs float error when counting whole tics in an elapsed time.
const TIC_EPSILON: f64 = 1e-9;
/// Momentum a tic command adds per unit of move, in map units per tic.
/// Source: `forwardmove*2048` in `P_MovePlayer`.
const THRUST_PER_MOVE: f64 = 2048.0 / 65536.0;
/// Most momentum along either axis, in map units per tic. Source: `MAXMOVE`.
const MAX_MOMENTUM: f64 = 30.0;
/// What ground friction leaves of the momentum each tic. Source: `FRICTION`.
const FRICTION: f64 = 0xE800 as f64 / 65536.0;
/// Momentum per tic above which a corpse half off a step keeps sliding.
/// Source: `FRACUNIT/4` in `P_XYMovement`.
pub(crate) const CORPSE_SLIDE_SPEED: f64 = 0.25;
/// Momentum below this on both axes, with no move held, stops the player.
/// Source: `STOPSPEED`.
const STOP_SPEED: f64 = 0x1000 as f64 / 65536.0;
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

/// A two-dimensional simulation vector in Doom map coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerVector {
    pub x: f64,
    pub y: f64,
}

impl PlayerVector {
    const ZERO: Self = Self { x: 0.0, y: 0.0 };
    fn add(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }
    fn scale(self, scalar: f64) -> Self {
        Self { x: self.x * scalar, y: self.y * scalar }
    }
    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }
    fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
    fn clamp_length(self, maximum: f64) -> Self {
        let length = self.length();
        if length > maximum { self.scale(maximum / length) } else { self }
    }
}

/// Intent sampled by the platform layer for one elapsed-time update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerCommand {
    /// Analog forward move in `-1..=1`, added to the held keys' move.
    pub forward: f64,
    /// Analog side move in `-1..=1`, positive to the right.
    pub strafe: f64,
    pub yaw_delta_radians: f64,
    /// The view's pitch, up positive, which shots follow when autoaim
    /// finds nothing, as Helion aims with free look.
    pub pitch_radians: f64,
    /// The movement keys held, built into classic tic commands.
    pub input: TicInput,
}

/// A physically simulated player body. Coordinates are Doom map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerBody {
    player_number: DoomPlayerNumber,
    position: MapPoint,
    feet_z: f64,
    velocity: PlayerVector,
    /// Upward momentum in map units per tic.
    vertical_momentum: f64,
    /// Eye height above the feet, lowered by landing and stepping up.
    /// Source: `viewheight`, `deltaviewheight`.
    view_height: f64,
    view_height_change: f64,
    /// Bob from the momentum, in squared map units per tic. Source: `bob`.
    bob: f64,
    /// Height of the drawn eye: feet, view height and bob, below the
    /// ceiling. Source: `viewz`.
    view_z: f64,
    yaw_radians: f64,
    /// Slope of the view, up positive, for shots autoaim finds no target
    /// for.
    aim_slope: f64,
    grounded: bool,
    teleport_hold_tics: u8,
    tic_remainder: f64,
    /// Where the last tic began and how far it turned the player, so a view
    /// between tics can be drawn.
    tic_start_position: MapPoint,
    blocked_moves: slide::BlockedMoves,
    tic_start_view_z: f64,
    tic_turn_radians: f64,
    tic_builder: TicCommandBuilder,
    keys: [[bool; 2]; 3],
    inventory: PlayerInventory,
    partial_suit_damage_count: u8,
    /// Whether the player's centre is in an exit sector, where no damage
    /// takes the last point of health. Source: `P_DamageMobj`.
    in_exit_sector: bool,
    /// Recent damage, at most [`MAX_DAMAGE_COUNT`], fading by one per tic;
    /// it reddens the view. Source: `damagecount`.
    pub(crate) damage_count: u8,
    /// Recent pickups, fading by one per tic; it tints the view gold.
    /// Source: `bonuscount`.
    pub(crate) bonus_count: u8,
    /// Where the monster that last hurt the player stood. Source:
    /// `attacker`.
    attacker: Option<MapPoint>,
    weapon: Option<PlayerWeapon>,
    /// Whether attack is held now.
    attack_held: bool,
    /// Whether attack was held since the last world tic.
    attack_pressed: bool,
    /// Set by a chainsaw hit: the next tic's command is a straight lunge.
    /// Source: `MF_JUSTATTACKED`.
    just_attacked: bool,
}

/// Damage that god mode and invulnerability cannot stop. Source:
/// `P_DamageMobj`.
const UNBLOCKABLE_DAMAGE: u16 = 1000;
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

    fn update_observed<L: Borrow<RuntimeLevel>>(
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

    /// A dead player's view sinks toward the floor and turns toward the
    /// killer; the pain flash fades only once the view faces it. Source:
    /// `P_DeathThink`.
    fn death_think(&mut self) {
        self.view_height = (self.view_height - 1.0).max(DEAD_VIEW_HEIGHT);
        self.view_height_change = 0.0;
        let Some(killer) = self.attacker else {
            self.damage_count = self.damage_count.saturating_sub(1);
            return;
        };
        let toward =
            (killer.y - self.position.y).atan2(killer.x - self.position.x);
        let delta = (toward - self.yaw_radians).rem_euclid(TAU);
        self.tic_turn_radians =
            if delta < DEATH_TURN_RADIANS || delta > TAU - DEATH_TURN_RADIANS {
                self.damage_count = self.damage_count.saturating_sub(1);
                if delta > std::f64::consts::PI { delta - TAU } else { delta }
            } else if delta < std::f64::consts::PI {
                DEATH_TURN_RADIANS
            } else {
                -DEATH_TURN_RADIANS
            };
        self.yaw_radians += self.tic_turn_radians;
    }

    /// Moves the view height by its change and speeds the change up, so a
    /// squatted or stepped-up view rises back to standing height. Source:
    /// `P_CalcHeight`.
    fn settle_view_height(&mut self) {
        self.view_height += self.view_height_change;
        if self.view_height > PLAYER_EYE_HEIGHT {
            self.view_height = PLAYER_EYE_HEIGHT;
            self.view_height_change = 0.0;
        }
        if self.view_height < MIN_VIEW_HEIGHT {
            self.view_height = MIN_VIEW_HEIGHT;
            if self.view_height_change <= 0.0 {
                self.view_height_change = FRACTION_UNIT;
            }
        }
        if self.view_height_change != 0.0 {
            self.view_height_change += VIEW_HEIGHT_RECOVERY;
            if self.view_height_change == 0.0 {
                self.view_height_change = FRACTION_UNIT;
            }
        }
    }

    /// One tic of vertical movement. Feet below the floor after a step up are
    /// raised to it, lowering the view by the same amount; a hard landing
    /// squats the view. Source: `P_ZMovement`.
    fn move_vertically(&mut self, level: &RuntimeLevel) {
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

    /// Builds player one at the level's player-one start.
    pub fn spawn(level: &RuntimeLevel) -> Result<Self, PlayerSpawnError> {
        Self::spawn_for_player(level, DoomPlayerNumber::One)
    }

    /// Builds a player at the start matching the selected Doom player slot.
    pub fn spawn_for_player(
        level: &RuntimeLevel,
        player_number: DoomPlayerNumber,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_campaign_state_for_player(
            level,
            PlayerInventory::new(),
            [[false; 2]; 3],
            player_number,
        )
    }

    /// Builds a player at the level start with inventory carried from the
    /// preceding map. Map-local keys and movement state start fresh.
    pub fn spawn_with_inventory(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_inventory_for_player(
            level,
            inventory,
            DoomPlayerNumber::One,
        )
    }

    /// Builds a selected Doom player with inventory carried from the previous
    /// map.
    pub fn spawn_with_inventory_for_player(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
        player_number: DoomPlayerNumber,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_campaign_state_for_player(
            level,
            inventory,
            [[false; 2]; 3],
            player_number,
        )
    }

    /// Builds a player with resources and key cards carried between maps.
    pub fn spawn_with_campaign_state(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
        keys: [[bool; 2]; 3],
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_campaign_state_for_player(
            level,
            inventory,
            keys,
            DoomPlayerNumber::One,
        )
    }

    /// Builds a selected Doom player with resources and key cards carried
    /// between maps.
    pub fn spawn_with_campaign_state_for_player(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
        keys: [[bool; 2]; 3],
        player_number: DoomPlayerNumber,
    ) -> Result<Self, PlayerSpawnError> {
        let start = level
            .player_start(player_number)
            .ok_or(PlayerSpawnError::MissingStart)?;
        let sector = level
            .point_sector(start.position)
            .map_err(|_| PlayerSpawnError::OutsideLevel)?;
        let bounds =
            level.sector(sector).ok_or(PlayerSpawnError::OutsideLevel)?;
        let feet_z = bounds.floor_height + start.height;
        let mut inventory = inventory;
        inventory.set_missing_weapons(level.missing_weapons());
        let weapon = PlayerWeapon::bring_up(&mut inventory);
        let body = Self {
            player_number,
            position: start.position,
            feet_z,
            velocity: PlayerVector::ZERO,
            vertical_momentum: 0.0,
            view_height: PLAYER_EYE_HEIGHT,
            view_height_change: 0.0,
            bob: 0.0,
            view_z: feet_z + PLAYER_EYE_HEIGHT,
            yaw_radians: f64::from(start.angle_degrees).to_radians(),
            aim_slope: 0.0,
            grounded: true,
            teleport_hold_tics: 0,
            tic_remainder: 0.0,
            tic_start_position: start.position,
            blocked_moves: slide::BlockedMoves::default(),
            tic_start_view_z: feet_z + PLAYER_EYE_HEIGHT,
            tic_turn_radians: 0.0,
            tic_builder: TicCommandBuilder::default(),
            keys,
            inventory,
            partial_suit_damage_count: 0,
            in_exit_sector: false,
            damage_count: 0,
            bonus_count: 0,
            attacker: None,
            weapon,
            attack_held: false,
            attack_pressed: false,
            just_attacked: false,
        };
        let check = check_position(level, start.position)
            .ok_or(PlayerSpawnError::OutsideLevel)?;
        if check.fits()
            && check.floor_z <= feet_z
            && check.ceiling_z - feet_z >= PLAYER_HEIGHT
            && blocking_thing_normal(
                level,
                start.position,
                feet_z,
                PlayerVector::ZERO,
            )
            .is_none()
            && blocking_actor_normal(
                level,
                start.position,
                feet_z,
                PlayerVector::ZERO,
                None,
            )
            .is_none()
        {
            Ok(body)
        } else {
            Err(PlayerSpawnError::InsufficientClearance)
        }
    }

    /// Inventory carried into the next level after level-local power effects
    /// expire. Cards are stored on the body and are not part of this value.
    #[must_use]
    pub fn inventory_for_next_level(self) -> PlayerInventory {
        self.inventory.for_next_level()
    }

    /// Key cards retained when the player advances to another map.
    #[must_use]
    pub const fn keys(self) -> [[bool; 2]; 3] {
        self.keys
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

    /// Checks the carried cards and skulls against a door lock.
    #[must_use]
    pub fn has_keys_for(&self, lock: KeyLock) -> bool {
        match lock {
            KeyLock::Color { color, item } => {
                let [red, blue, yellow] = self.keys;
                let [card, skull] = match color {
                    KeyColor::Red => red,
                    KeyColor::Blue => blue,
                    KeyColor::Yellow => yellow,
                };
                match item {
                    KeyItem::Card => card,
                    KeyItem::Skull => skull,
                    KeyItem::Either => card || skull,
                }
            }
            KeyLock::Any => self.keys.iter().flatten().any(|&held| held),
            KeyLock::All { by_color: false } => {
                self.keys.iter().flatten().all(|&held| held)
            }
            KeyLock::All { by_color: true } => {
                self.keys.iter().all(|&[card, skull]| card || skull)
            }
        }
    }

    #[must_use]
    pub fn eye_position(self) -> (MapPoint, f64) {
        (self.position, self.feet_z + self.view_height)
    }
    /// Position, eye height and yaw to draw between tics: the last tic's
    /// movement and keyboard turn, shown in part as far as the next tic has
    /// elapsed. Mouse turning is already in the yaw, so it is never delayed.
    #[must_use]
    pub fn view_pose(self) -> (MapPoint, f64, f64) {
        let position = self.position;
        let eye_z = self.view_z;
        let alpha = self.tic_remainder.clamp(0.0, 1.0);
        let start = self.tic_start_position;
        (
            MapPoint {
                x: start.x + (position.x - start.x) * alpha,
                y: start.y + (position.y - start.y) * alpha,
            },
            self.tic_start_view_z + (eye_z - self.tic_start_view_z) * alpha,
            self.yaw_radians - self.tic_turn_radians * (1.0 - alpha),
        )
    }

    #[must_use]
    pub const fn position(self) -> MapPoint {
        self.position
    }

    /// Doom player slot used to select this body's map start.
    #[must_use]
    pub const fn player_number(self) -> DoomPlayerNumber {
        self.player_number
    }
    #[must_use]
    pub const fn feet_z(self) -> f64 {
        self.feet_z
    }
    #[must_use]
    pub const fn yaw_radians(self) -> f64 {
        self.yaw_radians
    }

    /// Slope of the view for shots autoaim finds no target for.
    #[must_use]
    pub const fn aim_slope(&self) -> f64 {
        self.aim_slope
    }

    pub(crate) const fn set_yaw_radians(&mut self, yaw_radians: f64) {
        self.yaw_radians = yaw_radians;
    }
    #[must_use]
    pub const fn grounded(self) -> bool {
        self.grounded
    }

    /// Current health, armor and ammunition state.
    #[must_use]
    pub const fn inventory(self) -> PlayerInventory {
        self.inventory
    }

    /// The weapon in the player's view.
    #[must_use]
    pub const fn weapon(&self) -> Option<&PlayerWeapon> {
        self.weapon.as_ref()
    }

    /// Whether attack is held now.
    #[must_use]
    pub const fn attack_held(&self) -> bool {
        self.attack_held
    }

    /// Sets whether attack is held. A press shorter than a world tic still
    /// fires on the next one.
    pub fn hold_attack(&mut self, held: bool) {
        self.attack_held = held;
        self.attack_pressed |= held;
    }

    /// Changes to the weapon in number key `slot`, as classic Doom's keys
    /// 1 to 7 do.
    pub fn select_weapon_slot(&mut self, slot: u8) {
        if self.is_alive() {
            self.inventory.select_slot(slot);
        }
    }

    /// Steps the weapon one world tic. Returns the attack it fired.
    pub(crate) fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut GameplayRandom,
    ) -> Option<WeaponAttack> {
        let attack = std::mem::replace(&mut self.attack_pressed, false)
            || self.attack_held;
        let alive = self.is_alive();
        self.weapon.as_mut()?.tic(&mut WeaponInput {
            attack,
            alive,
            bob: self.bob,
            level_tics,
            inventory: &mut self.inventory,
            random,
        })
    }

    /// Makes the next tic a straight lunge forward, as a chainsaw hit
    /// does.
    pub(crate) const fn lunge(&mut self) {
        self.just_attacked = true;
    }

    /// Whether the weapon started an attack since the last call, which
    /// alerts monsters that hear it.
    pub(crate) fn take_weapon_noise(&mut self) -> bool {
        self.weapon.as_mut().is_some_and(PlayerWeapon::take_noise)
    }

    /// Whether this player still has health and can take part in simulation.
    #[must_use]
    pub const fn is_alive(self) -> bool {
        self.inventory.health > 0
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

    /// Applies damage after invulnerability and armor. Returns health lost.
    pub fn apply_damage(&mut self, amount: u16) -> u16 {
        self.apply_damage_from(amount, None)
    }

    /// Applies damage from a monster standing at `attacker`, or from none.
    pub fn apply_damage_from(
        &mut self,
        amount: u16,
        attacker: Option<MapPoint>,
    ) -> u16 {
        let amount = if self.in_exit_sector {
            amount.min(self.inventory.health.saturating_sub(1))
        } else {
            amount
        };
        if amount < UNBLOCKABLE_DAMAGE
            && (self.inventory.god_mode
                || self.inventory.powers.invulnerability_tics > 0)
        {
            return 0;
        }
        self.attacker = attacker;
        let (lost, taken) = self.inventory.apply_damage(amount);
        let count = u16::from(self.damage_count).saturating_add(taken);
        self.damage_count =
            u8::try_from(count.min(MAX_DAMAGE_COUNT.into())).unwrap_or(0);
        lost
    }

    /// Toggles god mode, restoring full health when it turns on, and
    /// returns whether it is now on.
    pub fn toggle_god_mode(&mut self) -> bool {
        let inventory = &mut self.inventory;
        inventory.god_mode = !inventory.god_mode;
        if inventory.god_mode && inventory.health > 0 {
            inventory.health = 100;
        }
        inventory.god_mode
    }

    /// Toggles the `IDCLIP` cheat, under which the player passes through
    /// walls and things, and returns whether it is now on.
    pub fn toggle_no_clipping(&mut self) -> bool {
        self.inventory.no_clipping = !self.inventory.no_clipping;
        self.inventory.no_clipping
    }

    /// The `IDFA` cheat, and with `keys` the `IDKFA` cheat: every weapon,
    /// full ammunition, blue armor and, with `keys`, every key.
    pub fn give_all_weapons(&mut self, keys: bool) {
        self.inventory.give_all_weapons();
        if keys {
            self.keys = [[true; 2]; 3];
        }
    }

    /// The `IDBEHOLD` cheat for `power`.
    pub fn toggle_power(&mut self, power: crate::BeholdPower) {
        self.inventory.toggle_power(power);
    }

    /// The `IDCHOPPERS` cheat: the chainsaw and a tic of invulnerability.
    pub fn give_choppers(&mut self) {
        self.inventory.give_choppers();
    }

    /// Where the monster that last hurt the player stood; `None` after
    /// damage from no monster.
    #[must_use]
    pub const fn attacker(&self) -> Option<MapPoint> {
        self.attacker
    }

    /// Recent damage that reddens the view, fading by one per tic.
    #[must_use]
    pub const fn damage_count(&self) -> u8 {
        self.damage_count
    }

    /// The COLORMAP row the whole view is drawn with whatever its light:
    /// the inverse greys under invulnerability, otherwise near full
    /// brightness under light amplification, blinking off as either runs
    /// out. Source: `fixedcolormap` in `P_PlayerThink`.
    #[must_use]
    pub fn fixed_colormap(&self) -> Option<u8> {
        let powers = self.inventory.powers();
        let (tics, row) = if powers.invulnerability_tics() > 0 {
            (powers.invulnerability_tics(), INVERSE_COLORMAP)
        } else {
            (powers.light_amplification_tics(), LIGHT_AMPLIFICATION_COLORMAP)
        };
        power_showing(tics).then_some(row)
    }

    /// Whether the weapon is drawn as fuzz: while the player is invisible,
    /// blinking back as invisibility runs out. Source: `R_DrawPSprite`.
    #[must_use]
    pub fn weapon_fuzz(&self) -> bool {
        power_showing(self.inventory.powers().invisibility_tics())
    }

    /// The PLAYPAL palette the view is drawn with: red for recent damage or
    /// a fresh berserk, gold for recent pickups, green while a radiation
    /// suit lasts and is not about to run out. Source: `ST_doPaletteStuff`.
    #[must_use]
    pub fn view_palette(&self) -> u8 {
        let powers = self.inventory.powers();
        let berserk_fade = if powers.berserk() {
            BERSERK_FADE_START
                .saturating_sub(powers.berserk_tics() >> BERSERK_FADE_SHIFT)
        } else {
            0
        };
        let red = u16::from(self.damage_count).max(berserk_fade);
        let suit = powers.radiation_suit_tics();
        if red > 0 {
            FIRST_RED_PALETTE + palette_step(red, RED_PALETTES)
        } else if self.bonus_count > 0 {
            FIRST_BONUS_PALETTE
                + palette_step(u16::from(self.bonus_count), BONUS_PALETTES)
        } else if power_showing(suit) {
            RADIATION_PALETTE
        } else {
            0
        }
    }

    /// Applies the special of the sector a live player stands on for one
    /// world tic: a secret found, damage every 32 tics of level time, and on
    /// an exit sector god mode off and an exit once health is 10 or less.
    /// Returns whether to exit. Source: `P_PlayerInSpecialSector`.
    pub(crate) fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool {
        if !self.is_alive() {
            return false;
        }
        let sector_id = level.point_sector(self.position).ok();
        if let Some(id) = sector_id
            && level.sector(id).is_some_and(|sector| {
                self.grounded && self.feet_z <= sector.floor_height
            })
        {
            level.find_secret(id);
        }
        let sector = sector_id.and_then(|id| level.sector(id));
        self.in_exit_sector = sector
            .and_then(|sector| sector.special.damage)
            .is_some_and(|damage| damage.ends_level);
        let damage = sector.and_then(|sector| {
            (self.grounded && self.feet_z <= sector.floor_height)
                .then_some(sector.special.damage)
                .flatten()
        });
        let Some(damage) = damage else { return false };
        if damage.ends_level {
            self.inventory.god_mode = false;
        }
        if level.level_tics().is_multiple_of(SECTOR_DAMAGE_TICS) {
            self.apply_sector_damage(SectorDamage {
                amount: level.player_damage(damage.amount),
                ..damage
            });
        }
        damage.ends_level && self.is_alive() && self.inventory.health <= 10
    }

    pub(crate) fn apply_sector_damage(&mut self, damage: SectorDamage) -> u16 {
        if self.inventory.powers.radiation_suit_tics > 0 {
            match damage.suit {
                SuitProtection::Full => return 0,
                SuitProtection::Partial => {
                    self.partial_suit_damage_count =
                        self.partial_suit_damage_count.wrapping_add(1);
                    // Doom's P_Random() < 5 leak is about one hit in 51.
                    // Use a repeatable approximation until gameplay has a
                    // shared random stream.
                    if !self.partial_suit_damage_count.is_multiple_of(51) {
                        return 0;
                    }
                }
                SuitProtection::None => {}
            }
        }
        self.apply_damage(damage.amount)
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

    /// Advances the body by elapsed seconds of its velocity, with no thrust or
    /// friction, and falls for each tic begun. Long frames use bounded
    /// collision substeps.
    pub fn advance(&mut self, mut level: &RuntimeLevel, elapsed_seconds: f64) {
        if !elapsed_seconds.is_finite()
            || elapsed_seconds <= 0.0
            || !self.is_finite()
        {
            return;
        }
        let elapsed = elapsed_seconds.min(MAX_ELAPSED_SECONDS);
        let _ = self.advance_displacement(
            &mut level,
            self.velocity.scale(elapsed),
            &mut |_, _, _| ControlFlow::Continue(()),
        );
        for _ in 0..(elapsed * TIC_RATE).ceil() as u32 {
            self.move_vertically(level);
        }
    }

    fn advance_displacement<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        horizontal_displacement: PlayerVector,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let horizontal_displacement = horizontal_displacement
            .clamp_length(MAX_SUBSTEP_DISTANCE * f64::from(MAX_SUBSTEPS));
        let steps = (horizontal_displacement.length() / MAX_SUBSTEP_DISTANCE)
            .ceil()
            .max(1.0) as u32;
        for _ in 0..steps {
            let from = self.position;
            self.advance_step(
                (*level).borrow(),
                horizontal_displacement.scale(1.0 / f64::from(steps)),
            );
            after_step(level, self, from)?;
        }
        ControlFlow::Continue(())
    }

    fn advance_step(
        &mut self,
        level: &RuntimeLevel,
        horizontal_delta: PlayerVector,
    ) {
        self.move_horizontally(level, horizontal_delta);
        // Derived from the resolved position so every horizontal path,
        // including a slide off a ledge, agrees on support. Feet below a
        // floor just stepped onto stay there until the tic's vertical move.
        if let Some(bounds) = check_position(level, self.position) {
            self.grounded = self.feet_z <= bounds.floor_z;
        }
    }

    /// Moves by `delta`, sliding along each constraint that rejects the
    /// remaining displacement. A fully blocked body keeps its position and
    /// loses its horizontal velocity.
    fn move_horizontally(&mut self, level: &RuntimeLevel, delta: PlayerVector) {
        let tolerance = delta.length() * 1e-9;
        let mut remaining = delta;
        let mut normals = [PlayerVector::ZERO; MAX_SLIDE_PASSES];
        for pass in 0..=MAX_SLIDE_PASSES {
            let attempted = add_point(self.position, remaining);
            let check = check_position(level, attempted);
            let thing_normal =
                blocking_thing_normal(level, attempted, self.feet_z, remaining);
            let actor_normal = blocking_actor_normal(
                level,
                attempted,
                self.feet_z,
                remaining,
                None,
            );
            if check.is_some_and(|check| self.can_enter(check))
                && thing_normal.is_none()
                && actor_normal.is_none()
            {
                self.position = attempted;
                return;
            }
            // Slide along the first responsible line the displacement
            // actually moves into. A rejection without such a line means
            // the body already overlaps its constraint, which sliding
            // cannot resolve.
            let line_constraint = check.and_then(|check| {
                self.constraining_lines_for(check)
                    .into_iter()
                    .flatten()
                    .filter_map(|line| self.constraint_normal(level, line))
                    .map(|normal| (normal, remaining.dot(normal)))
                    .find(|(_, into)| *into < 0.0)
            });
            let thing_constraint = thing_normal
                .map(|normal| (normal, remaining.dot(normal)))
                .filter(|(_, into)| *into < 0.0);
            let actor_constraint = actor_normal
                .map(|normal| (normal, remaining.dot(normal)))
                .filter(|(_, into)| *into < 0.0);
            let Some((normal, into)) =
                line_constraint.or(thing_constraint).or(actor_constraint)
            else {
                break;
            };
            let Some(slot) = normals.get_mut(pass) else { break };
            remaining = remaining.add(normal.scale(-into));
            *slot = normal;
            // Sliding along this constraint must not re-enter an earlier
            // one; that is a corner the body cannot leave in this direction.
            if normals
                .iter()
                .take(pass)
                .any(|earlier| remaining.dot(*earlier) < -tolerance)
            {
                break;
            }
            let velocity_into = self.velocity.dot(normal);
            if velocity_into < 0.0 {
                self.velocity = self.velocity.add(normal.scale(-velocity_into));
            }
        }
        self.velocity = PlayerVector::ZERO;
    }

    fn can_enter(self, check: PositionCheck) -> bool {
        check.fits()
            && check.ceiling_z - self.feet_z.max(check.floor_z) >= PLAYER_HEIGHT
            && check.floor_z - self.feet_z <= MAX_STEP_HEIGHT
    }

    /// Lines that may be responsible for rejecting `check`, most likely
    /// first.
    ///
    /// A floor that is too high to step onto is reported before a ceiling
    /// that is too low: the ceiling test assumes the body stands on the
    /// destination floor, which is meaningless when that floor is out of
    /// reach. Both are returned because a combined floor and ceiling can
    /// reject a destination whose individual lines are passable.
    fn constraining_lines_for(
        self,
        check: PositionCheck,
    ) -> [Option<usize>; 2] {
        if let Some(line) = check.blocking_line {
            return [Some(line), None];
        }
        if check.floor_z - self.feet_z > MAX_STEP_HEIGHT {
            return [
                check.floor_constraint_line,
                check.ceiling_constraint_line,
            ];
        }
        let destination_feet = self.feet_z.max(check.floor_z);
        if check.ceiling_z - destination_feet < PLAYER_HEIGHT {
            return [
                check.ceiling_constraint_line,
                check.floor_constraint_line,
            ];
        }
        [None, None]
    }

    /// Unit direction from a constraining line toward the body's current
    /// position.
    ///
    /// Contact inside the segment pushes away along its perpendicular, so
    /// the body slides along the line. A segment end touches a side of the
    /// body's square box, so it pushes away along that side's axis and the
    /// body slides past the end as a box does.
    fn constraint_normal(
        self,
        level: &RuntimeLevel,
        line_index: usize,
    ) -> Option<PlayerVector> {
        let line = level.line(line_index)?;
        let along = offset_between(line.start, line.end);
        let length = along.length();
        let (_, amount) =
            box_segment_contact(self.position, line.start, line.end);
        let nearest = add_point(line.start, along.scale(amount));
        let offset = offset_between(nearest, self.position);
        if length == 0.0 || amount <= 0.0 || amount >= 1.0 {
            return (offset.length() > 0.0).then(|| square_normal(offset));
        }
        // Contact inside the segment uses its exact perpendicular, so
        // sliding along an axis-aligned wall leaves the distance to that
        // wall bit-for-bit unchanged.
        let perpendicular =
            PlayerVector { x: -along.y, y: along.x }.scale(1.0 / length);
        let side = offset.dot(perpendicular);
        if side == 0.0 {
            return None;
        }
        Some(if side < 0.0 { perpendicular.scale(-1.0) } else { perpendicular })
    }

    fn is_finite(self) -> bool {
        self.position.x.is_finite()
            && self.position.y.is_finite()
            && self.feet_z.is_finite()
            && self.velocity.finite()
            && self.vertical_momentum.is_finite()
            && self.yaw_radians.is_finite()
    }
}

/// Whether a power's palette or colormap shows: always until its last 128
/// tics, then for 8 tics in 16.
const fn power_showing(tics: u16) -> bool {
    tics > POWER_WARNING_TICS || tics & POWER_BLINK_TICS != 0
}

/// One palette per eight counts, rounded up, below `palettes`.
fn palette_step(count: u16, palettes: u8) -> u8 {
    u8::try_from(count.div_ceil(8)).unwrap_or(u8::MAX).min(palettes - 1)
}

fn add_point(point: MapPoint, vector: PlayerVector) -> MapPoint {
    MapPoint { x: point.x + vector.x, y: point.y + vector.y }
}
fn offset_between(from: MapPoint, to: MapPoint) -> PlayerVector {
    PlayerVector { x: to.x - from.x, y: to.y - from.y }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerSpawnError {
    MissingStart,
    OutsideLevel,
    InsufficientClearance,
}

#[cfg(test)]
mod tests;

/// The slope along a view pitched `pitch_radians`, level when the pitch is
/// not a finite angle short of straight up or down.
fn aim_slope(pitch_radians: f64) -> f64 {
    if pitch_radians.is_finite() && pitch_radians.abs() < MAX_AIM_PITCH {
        pitch_radians.tan()
    } else {
        0.0
    }
}
