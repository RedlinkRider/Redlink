//! The player: its body, inventory and weapon, and how it starts a level.

use crate::level::{
    DoomPlayerNumber, MapPoint, PLAYER_HEIGHT, RestoreError, RuntimeLevel,
    SightBody, SilentArrival,
};
use crate::random::GameplayRandom;
use crate::specials::KeyLock;
use crate::tic_command::{TicCommand, TicCommandBuilder, TicInput};
use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

mod contact;
mod damage;
mod interactions;
mod inventory;
mod keys;
mod movement;
mod powers;
mod slide;
mod substep;
mod view;
mod weapon;

pub use inventory::{AmmoType, PlayerInventory, WeaponType};
use keys::PlayerKeys;
pub use powers::PlayerPowers;
pub use view::TintStrength;
use weapon::WeaponInput;
pub use weapon::{PlayerWeapon, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack};

/// Standing eye height above the player's feet, below the top of the body
/// so the view stays clear of a ceiling the body only just fits under.
pub const PLAYER_EYE_HEIGHT: f64 = 41.0;

const TIC_RATE: f64 = 35.0;

/// A two-dimensional simulation vector in Doom map coordinates.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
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
    /// Whether the mouse button for moving forward is held; a double click
    /// of it is a use. Leave it false for a key, or to turn that off.
    pub mouse_forward_held: bool,
    /// Whether the mouse button for strafing is held, as
    /// [`Self::mouse_forward_held`]. Source: `mousebstrafe`.
    pub mouse_strafe_held: bool,
}

/// A physically simulated player body. Coordinates are Doom map coordinates.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{DoomPlayerNumber, MapPoint, PlayerBody};
/// use redlink_engine::{PlayerSpawnError, WeaponType};
///
/// let level = room::level()?;
/// let mut player = PlayerBody::spawn(&level)?;
/// let center = MapPoint { x: 0.0, y: 0.0 };
/// assert_eq!((player.position(), player.feet_z()), (center, 0.0));
/// assert_eq!(player.player_number(), DoomPlayerNumber::One);
/// assert!(player.is_alive() && player.grounded());
/// // Eyes are 41 units above the feet.
/// assert_eq!(player.eye_position(), (center, 41.0));
/// assert_eq!((player.yaw_radians(), player.aim_slope()), (0.0, 0.0));
/// assert_eq!(player.speed(), 0.0);
///
/// // The weapon change starts with the next tic.
/// player.select_weapon_slot(1);
/// assert_eq!(player.inventory().pending_weapon(), Some(WeaponType::Fist));
/// player.hold_attack(true);
/// assert!(player.attack_held());
///
/// // An imp at `claws` scratches the player.
/// let claws = MapPoint { x: -40.0, y: 0.0 };
/// assert_eq!(player.apply_damage_from(10, Some(claws)), 10);
/// assert_eq!((player.damage_count(), player.attacker()), (10, Some(claws)));
///
/// // Into the next level with what the player carries.
/// let carried = player.inventory_for_next_level();
/// let next = PlayerBody::spawn_with_inventory(&level, carried)?;
/// assert_eq!(next.inventory().health(), 90);
/// let two = DoomPlayerNumber::Two;
/// let missing = Err(PlayerSpawnError::MissingStart);
/// assert_eq!(PlayerBody::spawn_for_player(&level, two), missing);
/// assert_eq!(PlayerBody::spawn_with_inventory_for_player(&level, carried, two), missing);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlayerBody {
    player_number: DoomPlayerNumber,
    position: MapPoint,
    feet_z: f64,
    velocity: PlayerVector,
    /// The part of `velocity` from the player's own moves, which alone bobs
    /// the view under Boom rules. Source: MBF's `momx`, `momy` of `player_t`.
    own_velocity: PlayerVector,
    /// Upward momentum in map units per tic.
    vertical_momentum: f64,
    /// Eye height above the feet, lowered by landing and stepping up.
    /// Source: `viewheight`, `deltaviewheight`.
    view_height: f64,
    view_height_change: f64,
    /// Bob from the player's motion, in squared map units per tic. Source: `bob`.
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
    /// Whether this tic's move makes the player grunt. Not saved: every tic
    /// takes it.
    #[serde(skip)]
    grunts: bool,
    teleport_hold_tics: u8,
    pending_mouse_strafe: f64,
    /// How far the mouse turned the player since the last tic, in radians.
    /// Only for `tic_command`. Not saved: every tic takes it.
    #[serde(skip)]
    pending_mouse_turn: f64,
    /// What the player did in the tic, for the caller to show. Not saved:
    /// every tic takes it.
    #[serde(skip)]
    tic_command: TicCommand,
    /// Where the last tic began and how far it turned the player, so a view
    /// between tics can be drawn.
    tic_start_position: MapPoint,
    /// Not saved: every tic takes them.
    #[serde(skip)]
    blocked_moves: slide::BlockedMoves,
    /// The silent teleport that just broke off the move, whose rest goes on
    /// where it led. Not saved: every tic clears it.
    #[serde(skip)]
    silent_teleport: Option<SilentArrival>,
    tic_start_view_z: f64,
    tic_start_view_bob: f64,
    tic_turn_radians: f64,
    tic_builder: TicCommandBuilder,
    keys: PlayerKeys,
    inventory: PlayerInventory,
    /// Whether the exit just taken leaves the inventory behind. Not saved: no
    /// game is saved between the exit and the next level.
    #[serde(skip)]
    loses_inventory: bool,
    /// Whether the player's centre is in an exit sector, where no damage
    /// takes the last point of health. Source: `P_DamageMobj`.
    in_exit_sector: bool,
    /// Whether god mode stops all damage by the rules of the level. Not saved:
    /// every tic sets it.
    #[serde(skip)]
    absolute_god_mode: bool,
    /// Recent damage, at most [`damage::MAX_DAMAGE_COUNT`], fading by one per tic;
    /// it reddens the view. Source: `damagecount`.
    damage_count: u8,
    /// Recent pickups, fading by one per tic; it tints the view gold.
    /// Source: `bonuscount`.
    bonus_count: u8,
    /// Where the monster that last hurt the player stood. Source:
    /// `attacker`.
    attacker: Option<MapPoint>,
    /// The pain sound queued by damage, drained once per world tic.
    /// Not saved: a loaded game starts silent.
    #[serde(skip)]
    pending_sound: Option<SoundEffect>,
    /// The death sound waiting for its death state to start.
    death_sound: Option<damage::DeathSound>,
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
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing or outside the
    /// level.
    pub fn spawn(level: &RuntimeLevel) -> Result<Self, PlayerSpawnError> {
        Self::spawn_for_player(level, DoomPlayerNumber::One)
    }

    /// Builds a player at the start matching the selected Doom player slot.
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing or outside the
    /// level.
    pub fn spawn_for_player(
        level: &RuntimeLevel,
        player_number: DoomPlayerNumber,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_inventory_for_player(
            level,
            PlayerInventory::new(level.definitions()),
            player_number,
        )
    }

    /// Builds a player at the level start with inventory carried from the
    /// preceding map. Map-local keys and movement state start fresh.
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing or outside the
    /// level.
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
    /// map. See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`PlayerSpawnError`] if the start is missing or outside the
    /// level.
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
        inventory.follow_rules_of(level);
        let weapon =
            PlayerWeapon::bring_up(level.definitions(), &mut inventory);
        Ok(Self {
            player_number,
            position: start.position,
            feet_z,
            velocity: PlayerVector::ZERO,
            own_velocity: PlayerVector::ZERO,
            vertical_momentum: 0.0,
            view_height: PLAYER_EYE_HEIGHT,
            view_height_change: 0.0,
            bob: 0.0,
            view_z: feet_z + PLAYER_EYE_HEIGHT,
            view_bob: 0.0,
            yaw_radians: f64::from(start.angle_degrees).to_radians(),
            aim_slope: 0.0,
            grounded: true,
            grunts: false,
            teleport_hold_tics: 0,
            pending_mouse_strafe: 0.0,
            pending_mouse_turn: 0.0,
            tic_command: TicCommand::default(),
            tic_start_position: start.position,
            blocked_moves: slide::BlockedMoves::default(),
            silent_teleport: None,
            tic_start_view_z: feet_z + PLAYER_EYE_HEIGHT,
            tic_start_view_bob: 0.0,
            tic_turn_radians: 0.0,
            tic_builder: TicCommandBuilder::default(),
            keys: PlayerKeys::default(),
            inventory,
            loses_inventory: false,
            in_exit_sector: false,
            absolute_god_mode: false,
            damage_count: 0,
            bonus_count: 0,
            attacker: None,
            pending_sound: None,
            death_sound: None,
            weapon,
            attack_held: false,
            attack_pressed: false,
            just_attacked: false,
        })
    }

    /// Goes on with the definitions and rules of `level` after loading a game.
    pub(crate) fn restore_definitions(
        &mut self,
        level: &RuntimeLevel,
    ) -> Result<(), RestoreError> {
        self.inventory.follow_rules_of(level);
        let game = level.definitions();
        self.weapon.as_mut().map_or(Ok(()), |it| it.restore_states(game))
    }

    /// Inventory carried into the next level after level-local power effects
    /// expire. Key cards stay behind, as in `G_PlayerFinishLevel`. An exit
    /// that resets the inventory leaves what a new game starts with.
    /// See the [example](Self).
    #[must_use]
    pub fn inventory_for_next_level(self) -> PlayerInventory {
        if self.loses_inventory {
            self.inventory.for_new_game()
        } else {
            self.inventory.for_next_level()
        }
    }

    /// Leaves the inventory behind at the exit just taken. It shows until the
    /// level is gone.
    pub(crate) const fn lose_inventory_at_exit(&mut self) {
        self.loses_inventory = true;
    }

    /// Checks the carried cards and skulls against a door lock.
    /// See the [example](crate::PlayerInventory).
    #[must_use]
    pub fn has_keys_for(&self, lock: KeyLock) -> bool {
        self.keys.opens(lock)
    }

    #[must_use]
    /// Horizontal position in map units. See the [example](Self).
    pub const fn position(self) -> MapPoint {
        self.position
    }

    /// Doom player slot used to select this body's map start.
    /// See the [example](Self).
    #[must_use]
    pub const fn player_number(self) -> DoomPlayerNumber {
        self.player_number
    }
    #[must_use]
    /// Height of the bottom of the player in map units.
    /// See the [example](Self).
    pub const fn feet_z(self) -> f64 {
        self.feet_z
    }

    /// How fast the player got ahead in the last tic, in map units per second,
    /// not counting up and down. See the [example](Self).
    #[must_use]
    pub fn speed(&self) -> f64 {
        let from = self.tic_start_position;
        let (x, y) = (self.position.x - from.x, self.position.y - from.y);
        x.hypot(y) * TIC_RATE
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
    /// See the [example](Self).
    pub const fn yaw_radians(self) -> f64 {
        self.yaw_radians
    }

    /// Slope of the view for shots autoaim finds no target for.
    /// See the [example](Self).
    #[must_use]
    pub const fn aim_slope(&self) -> f64 {
        self.aim_slope
    }

    pub(crate) const fn set_yaw_radians(&mut self, yaw_radians: f64) {
        self.yaw_radians = yaw_radians;
    }
    #[must_use]
    /// Whether the player is standing on the floor. See the [example](Self).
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

    /// The weapon in the player's view. See the [example](crate::PlayerWeapon).
    #[must_use]
    pub const fn weapon(&self) -> Option<&PlayerWeapon> {
        self.weapon.as_ref()
    }

    /// Whether attack is held now. See the [example](Self).
    #[must_use]
    pub const fn attack_held(&self) -> bool {
        self.attack_held
    }

    /// Sets whether attack is held. A press shorter than a world tic still
    /// fires on the next one. See the [example](Self).
    pub fn hold_attack(&mut self, held: bool) {
        self.attack_held = held;
        self.attack_pressed |= held;
    }

    /// Changes to the weapon in number key `slot`, as classic Doom's keys 1 to
    /// 7 do. ID24's weapons are in 8 and 9. See the [example](Self).
    pub fn select_weapon_slot(&mut self, slot: u8) {
        if self.is_alive() {
            self.inventory.select_slot(slot, false, self.keys);
        }
    }

    /// Selects a number-key slot, optionally allowing slot 1 to switch from
    /// the chainsaw to fists without berserk.
    pub fn select_weapon_slot_with_fists(
        &mut self,
        slot: u8,
        always_allow_fists: bool,
    ) {
        if self.is_alive() {
            self.inventory.select_slot(slot, always_allow_fists, self.keys);
        }
    }

    /// Steps the weapon one world tic. Returns the attacks it fired; only a
    /// patch makes them more than one.
    pub(crate) fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut GameplayRandom,
    ) -> Vec<WeaponAttack> {
        let attack = std::mem::replace(&mut self.attack_pressed, false)
            || self.attack_held;
        let alive = self.is_alive();
        let mut input = WeaponInput {
            attack,
            alive,
            bob: self.bob,
            level_tics,
            inventory: &mut self.inventory,
            keys: self.keys,
            random,
            attacks: Vec::new(),
        };
        if let Some(weapon) = &mut self.weapon {
            weapon.tic(&mut input);
        }
        input.attacks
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

    pub(crate) fn take_weapon_sound(&mut self) -> Option<SoundEffect> {
        self.weapon.as_mut()?.take_sound()
    }

    /// Whether this player still has health and can take part in simulation.
    /// See the [example](Self).
    #[must_use]
    pub const fn is_alive(self) -> bool {
        self.inventory.health > 0
    }

    /// Toggles god mode, restoring health when it turns on, and returns
    /// whether it is now on. See the [example](crate::PlayerInventory).
    pub fn toggle_god_mode(&mut self) -> bool {
        let inventory = &mut self.inventory;
        inventory.god_mode = !inventory.god_mode;
        if inventory.god_mode && inventory.health > 0 {
            inventory.restore_god_health();
        }
        inventory.god_mode
    }

    /// Toggles the `IDCLIP` cheat, under which the player passes through walls
    /// and things, and returns whether it is now on.
    /// See the [example](crate::PlayerInventory).
    pub fn toggle_no_clipping(&mut self) -> bool {
        self.inventory.no_clipping = !self.inventory.no_clipping;
        self.inventory.no_clipping
    }

    /// The `IDFA` cheat, and with `keys` the `IDKFA` cheat: every weapon, full
    /// ammunition, blue armor and, with `keys`, every key.
    /// See the [example](crate::PlayerInventory).
    pub fn give_all_weapons(&mut self, keys: bool) {
        self.inventory.give_all_weapons(keys);
        if keys {
            self.keys = PlayerKeys::ALL;
        }
    }

    /// The `IDBEHOLD` cheat for `power`.
    /// See the [example](crate::PlayerPowers).
    pub fn toggle_power(&mut self, power: crate::BeholdPower) {
        self.inventory.toggle_power(power);
    }

    /// The `IDCHOPPERS` cheat: the chainsaw and a tic of invulnerability.
    /// See the [example](crate::PlayerInventory).
    pub fn give_choppers(&mut self) {
        self.inventory.give_choppers();
    }

    /// Where the monster that last hurt the player stood; `None` after damage
    /// from no monster. See the [example](Self).
    #[must_use]
    pub const fn attacker(&self) -> Option<MapPoint> {
        self.attacker
    }

    /// Recent damage that reddens the view, fading by one per tic.
    /// See the [example](Self).
    #[must_use]
    pub const fn damage_count(&self) -> u8 {
        self.damage_count
    }
}

/// Whether the opening at a player start admits a body standing at `feet_z`
/// and no solid thing or actor is in its way.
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
}

#[cfg(test)]
mod tests;
