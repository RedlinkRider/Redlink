//! The player: its body, inventory and weapon, and how it starts a level.

use crate::level::{DoomPlayerNumber, MapPoint, RuntimeLevel, SightBody};
use crate::random::GameplayRandom;
use crate::specials::KeyLock;
use crate::tic_command::{TicCommandBuilder, TicInput};
use redlink_definitions::SoundEffect;

mod damage;
mod interactions;
mod inventory;
mod keys;
mod movement;
mod position;
mod powers;
mod slide;
mod substep;
mod trace;
mod view;
mod weapon;

pub use inventory::{AmmoType, PlayerInventory, WeaponType};
use keys::PlayerKeys;
pub(crate) use movement::CORPSE_SLIDE_SPEED;
pub(crate) use position::overlapping_solid_thing;
pub use position::{
    PositionCheck, PositionQueryInput, PositionQueryResult, check_position,
    query_position,
};
use position::{blocking_actor_normal, blocking_thing_normal};
pub use powers::PlayerPowers;
pub use trace::{ActorTraceHit, ActorTracePoint, trace_actors};
pub(crate) use trace::{
    hitscan_actors, hitscan_thing_fraction, segment_box_fractions,
    segment_diagonal_fraction,
};
pub use view::TintStrength;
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

const TIC_RATE: f64 = 35.0;

/// A two-dimensional simulation vector in Doom map coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerVector {
    /// Eastward component.
    pub x: f64,
    /// Northward component.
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
    /// Mouse side move in classic tic-command units, positive to the right.
    pub mouse_strafe: f64,
    /// Change in facing angle in radians.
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
    /// How much of `view_z` is bob.
    view_bob: f64,
    yaw_radians: f64,
    /// Slope of the view, up positive, for shots autoaim finds no target
    /// for.
    aim_slope: f64,
    grounded: bool,
    hard_landing: bool,
    teleport_hold_tics: u8,
    pending_mouse_strafe: f64,
    /// Where the last tic began and how far it turned the player, so a view
    /// between tics can be drawn.
    tic_start_position: MapPoint,
    blocked_moves: slide::BlockedMoves,
    tic_start_view_z: f64,
    tic_start_view_bob: f64,
    tic_turn_radians: f64,
    tic_builder: TicCommandBuilder,
    keys: PlayerKeys,
    inventory: PlayerInventory,
    /// Whether the player's centre is in an exit sector, where no damage
    /// takes the last point of health. Source: `P_DamageMobj`.
    in_exit_sector: bool,
    /// Recent damage, at most [`damage::MAX_DAMAGE_COUNT`], fading by one per tic;
    /// it reddens the view. Source: `damagecount`.
    damage_count: u8,
    /// Recent pickups, fading by one per tic; it tints the view gold.
    /// Source: `bonuscount`.
    bonus_count: u8,
    /// Where the monster that last hurt the player stood. Source:
    /// `attacker`.
    attacker: Option<MapPoint>,
    /// The pain cue queued by damage, drained once per world tic.
    pending_sound: Option<SoundEffect>,
    /// The death cue waiting for its death state to start.
    death_cue: Option<damage::DeathCue>,
    weapon: Option<PlayerWeapon>,
    /// Whether attack is held now.
    attack_held: bool,
    /// Whether attack was held since the last world tic.
    attack_pressed: bool,
    /// Set by a chainsaw hit: the next tic's command is a straight lunge.
    /// Source: `MF_JUSTATTACKED`.
    just_attacked: bool,
}

impl PlayerBody {
    /// Builds player one at the level's player-one start.
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing, outside the
    /// level or obstructed.
    pub fn spawn(level: &RuntimeLevel) -> Result<Self, PlayerSpawnError> {
        Self::spawn_for_player(level, DoomPlayerNumber::One)
    }

    /// Builds a player at the start matching the selected Doom player slot.
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing, outside the
    /// level or obstructed.
    pub fn spawn_for_player(
        level: &RuntimeLevel,
        player_number: DoomPlayerNumber,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_inventory_for_player(
            level,
            PlayerInventory::new(),
            player_number,
        )
    }

    /// Builds a player at the level start with inventory carried from the
    /// preceding map. Map-local keys and movement state start fresh.
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing, outside the
    /// level or obstructed.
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
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing, outside the
    /// level or obstructed.
    pub fn spawn_with_inventory_for_player(
        level: &RuntimeLevel,
        mut inventory: PlayerInventory,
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
        let check = check_position(level, start.position)
            .ok_or(PlayerSpawnError::OutsideLevel)?;
        if !spawn_fits(level, check, start.position, feet_z) {
            return Err(PlayerSpawnError::InsufficientClearance);
        }
        inventory.set_missing_weapons(level.missing_weapons());
        let weapon = PlayerWeapon::bring_up(&mut inventory);
        Ok(Self {
            player_number,
            position: start.position,
            feet_z,
            velocity: PlayerVector::ZERO,
            vertical_momentum: 0.0,
            view_height: PLAYER_EYE_HEIGHT,
            view_height_change: 0.0,
            bob: 0.0,
            view_z: feet_z + PLAYER_EYE_HEIGHT,
            view_bob: 0.0,
            yaw_radians: f64::from(start.angle_degrees).to_radians(),
            aim_slope: 0.0,
            grounded: true,
            hard_landing: false,
            teleport_hold_tics: 0,
            pending_mouse_strafe: 0.0,
            tic_start_position: start.position,
            blocked_moves: slide::BlockedMoves::default(),
            tic_start_view_z: feet_z + PLAYER_EYE_HEIGHT,
            tic_start_view_bob: 0.0,
            tic_turn_radians: 0.0,
            tic_builder: TicCommandBuilder::default(),
            keys: PlayerKeys::default(),
            inventory,
            in_exit_sector: false,
            damage_count: 0,
            bonus_count: 0,
            attacker: None,
            pending_sound: None,
            death_cue: None,
            weapon,
            attack_held: false,
            attack_pressed: false,
            just_attacked: false,
        })
    }

    /// Inventory carried into the next level after level-local power effects
    /// expire. Key cards stay behind, as in `G_PlayerFinishLevel`.
    #[must_use]
    pub fn inventory_for_next_level(self) -> PlayerInventory {
        self.inventory.for_next_level()
    }

    /// Checks the carried cards and skulls against a door lock.
    #[must_use]
    pub fn has_keys_for(&self, lock: KeyLock) -> bool {
        self.keys.opens(lock)
    }

    #[must_use]
    /// Horizontal position in map units.
    pub const fn position(self) -> MapPoint {
        self.position
    }

    /// Doom player slot used to select this body's map start.
    #[must_use]
    pub const fn player_number(self) -> DoomPlayerNumber {
        self.player_number
    }
    #[must_use]
    /// Height of the bottom of the player in map units.
    pub const fn feet_z(self) -> f64 {
        self.feet_z
    }

    /// The body as monsters' sight and attacks see it.
    pub(crate) const fn sight_body(&self) -> SightBody {
        SightBody {
            position: self.position,
            feet_z: self.feet_z,
            height: PLAYER_HEIGHT,
        }
    }

    #[must_use]
    /// Facing angle in radians from the positive x-axis.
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
    /// Whether the player is standing on the floor.
    pub const fn grounded(self) -> bool {
        self.grounded
    }

    /// Current health, armor and ammunition state.
    ///
    /// ```
    /// use redlink_engine::{AmmoType, PlayerBody};
    ///
    /// fn status(player: &PlayerBody) {
    ///     let inventory = player.inventory();
    ///     let ammo = AmmoType::Shells;
    ///     println!("health {} armor {}", inventory.health(), inventory.armor());
    ///     println!("shells {}/{}", inventory.ammo(ammo), inventory.max_ammo(ammo));
    ///     if inventory.powers().invulnerability_tics() > 0 {
    ///         println!("Invulnerable");
    ///     }
    ///     if let Some(weapon) = player.weapon() {
    ///         println!("{:?} at {:?}", inventory.ready_weapon(), weapon.offset(1.0));
    ///     }
    /// }
    /// ```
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

    pub(crate) fn take_weapon_sound(
        &mut self,
    ) -> Option<SoundEffect> {
        self.weapon.as_mut()?.take_sound()
    }

    /// Whether this player still has health and can take part in simulation.
    #[must_use]
    pub const fn is_alive(self) -> bool {
        self.inventory.health > 0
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
            self.keys = PlayerKeys::ALL;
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
}

/// Whether the opening at a player start admits a body standing at `feet_z`
/// and no solid thing or actor is in its way.
fn spawn_fits(
    level: &RuntimeLevel,
    opening: PositionCheck,
    position: MapPoint,
    feet_z: f64,
) -> bool {
    let still = PlayerVector::ZERO;
    opening.fits()
        && opening.floor_z <= feet_z
        && opening.ceiling_z - feet_z >= PLAYER_HEIGHT
        && blocking_thing_normal(level, position, feet_z, still).is_none()
        && blocking_actor_normal(level, position, feet_z, still, None).is_none()
}

fn add_point(point: MapPoint, vector: PlayerVector) -> MapPoint {
    MapPoint { x: point.x + vector.x, y: point.y + vector.y }
}
fn offset_between(from: MapPoint, to: MapPoint) -> PlayerVector {
    PlayerVector { x: to.x - from.x, y: to.y - from.y }
}

/// Why the selected player could not enter the level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PlayerSpawnError {
    /// No start matches the selected player number.
    #[error("the map has no start for this player")]
    MissingStart,
    /// The start could not be located in the level geometry.
    #[error("the player start is outside the level")]
    OutsideLevel,
    /// A wall or insufficient vertical space obstructs the player.
    #[error("the player does not fit at the start position")]
    InsufficientClearance,
}

#[cfg(test)]
mod tests;
