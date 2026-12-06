//! Player-body movement and collision against a runtime map.

use std::borrow::Borrow;
use std::ops::ControlFlow;

use crate::level::{
    ActorId, MapPoint, RuntimeLevel, RuntimeLine, RuntimeSectorId, SkillLevel,
};
use crate::things::{
    DoomPickupKind, DoomThingSpawnHeight, doom_thing_appearance,
};

use crate::specials::{
    KeyColor, KeyItem, KeyLock, SectorDamage, SuitProtection,
};

mod interactions;

/// Radius of the classic player collision cylinder.
pub const PLAYER_RADIUS: f64 = 16.0;
/// Height of the classic player collision cylinder.
pub const PLAYER_HEIGHT: f64 = 56.0;
/// Standing eye height above the player's feet, below the top of the body
/// so the view stays clear of a ceiling the body only just fits under.
pub const PLAYER_EYE_HEIGHT: f64 = 41.0;
/// Highest ledge the player can walk up.
pub const MAX_STEP_HEIGHT: f64 = 24.0;

const BLOCKING_LINE: u32 = 0x0001;
const GRAVITY: f64 = 800.0;
const MAX_SUBSTEP_DISTANCE: f64 = 8.0;
const MAX_SUBSTEPS: u32 = 128;
/// Margin by which a line may overlap the nominal radius without touching.
///
/// Classic Doom treats a body resting exactly flush against a line as not
/// touching it, which keeps passages exactly as wide as the body usable.
/// Floating-point positions are never exactly flush, so the same passages
/// need a small explicit margin.
const CONTACT_TOLERANCE: f64 = 1.0 / 64.0;
/// Constraints one displacement substep may slide along before stopping.
const MAX_SLIDE_PASSES: usize = 4;
/// Maximum event-response interval; this is numerical integration, not a simulation tick.
const MAX_COMMAND_SEGMENT_SECONDS: f64 = 0.001;
const MAX_ELAPSED_SECONDS: f64 = 0.25;
const POWER_TIC_RATE: f64 = 35.0;
const INVULNERABILITY_TICS: u16 = 30 * 35;
const INVISIBILITY_TICS: u16 = 60 * 35;
const RADIATION_SUIT_TICS: u16 = 60 * 35;
const LIGHT_AMPLIFICATION_TICS: u16 = 120 * 35;
const PLAYER_ACCELERATION: f64 = 1_800.0;
/// Grounded damping; full-strength thrust reaches MAX_SPEED asymptotically.
const GROUND_DAMPING: f64 = PLAYER_ACCELERATION / MAX_SPEED;
const MAX_SPEED: f64 = 400.0;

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
    pub forward: f64,
    pub strafe: f64,
    pub yaw_delta_radians: f64,
}

/// Ammunition carried independently of the currently selected weapon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AmmoType {
    Bullets,
    Shells,
    Rockets,
    Cells,
}

/// Basic health, armor, and ammunition state gained from nonweapon pickups.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerInventory {
    health: u16,
    armor: u16,
    armor_class: u8,
    ammo: Ammunition,
    backpack: bool,
    powers: PlayerPowers,
}

/// Active Doom power-up state, with timed effects measured in classic tics.
///
/// TODO: Connect invisibility and light amplification to actor and renderer
/// consumers, and connect computer-map state to automap behavior.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlayerPowers {
    invulnerability_tics: u16,
    invisibility_tics: u16,
    radiation_suit_tics: u16,
    light_amplification_tics: u16,
    berserk: bool,
    computer_map: bool,
}

impl PlayerPowers {
    const fn new() -> Self {
        Self {
            invulnerability_tics: 0,
            invisibility_tics: 0,
            radiation_suit_tics: 0,
            light_amplification_tics: 0,
            berserk: false,
            computer_map: false,
        }
    }

    #[must_use]
    pub const fn invulnerability_tics(self) -> u16 {
        self.invulnerability_tics
    }

    #[must_use]
    pub const fn invisibility_tics(self) -> u16 {
        self.invisibility_tics
    }

    #[must_use]
    pub const fn radiation_suit_tics(self) -> u16 {
        self.radiation_suit_tics
    }

    #[must_use]
    pub const fn light_amplification_tics(self) -> u16 {
        self.light_amplification_tics
    }

    #[must_use]
    pub const fn berserk(self) -> bool {
        self.berserk
    }

    #[must_use]
    pub const fn computer_map(self) -> bool {
        self.computer_map
    }

    fn advance(&mut self, elapsed_tics: u16) {
        self.invulnerability_tics =
            self.invulnerability_tics.saturating_sub(elapsed_tics);
        self.invisibility_tics =
            self.invisibility_tics.saturating_sub(elapsed_tics);
        self.radiation_suit_tics =
            self.radiation_suit_tics.saturating_sub(elapsed_tics);
        self.light_amplification_tics =
            self.light_amplification_tics.saturating_sub(elapsed_tics);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Ammunition {
    bullets: u16,
    shells: u16,
    rockets: u16,
    cells: u16,
}

impl Ammunition {
    const fn new() -> Self {
        Self { bullets: 50, shells: 0, rockets: 0, cells: 0 }
    }

    const fn get(self, kind: AmmoType) -> u16 {
        match kind {
            AmmoType::Bullets => self.bullets,
            AmmoType::Shells => self.shells,
            AmmoType::Rockets => self.rockets,
            AmmoType::Cells => self.cells,
        }
    }

    fn get_mut(&mut self, kind: AmmoType) -> &mut u16 {
        match kind {
            AmmoType::Bullets => &mut self.bullets,
            AmmoType::Shells => &mut self.shells,
            AmmoType::Rockets => &mut self.rockets,
            AmmoType::Cells => &mut self.cells,
        }
    }
}

impl PlayerInventory {
    const fn new() -> Self {
        Self {
            health: 100,
            armor: 0,
            armor_class: 0,
            ammo: Ammunition::new(),
            backpack: false,
            powers: PlayerPowers::new(),
        }
    }

    /// State retained when the player starts another campaign map.
    #[must_use]
    pub fn for_next_level(mut self) -> Self {
        self.powers = PlayerPowers::new();
        self
    }

    #[must_use]
    pub const fn health(self) -> u16 {
        self.health
    }

    #[must_use]
    pub const fn armor(self) -> u16 {
        self.armor
    }

    #[must_use]
    pub const fn armor_class(self) -> u8 {
        self.armor_class
    }

    #[must_use]
    pub const fn ammo(self, kind: AmmoType) -> u16 {
        self.ammo.get(kind)
    }

    /// Maximum carried ammunition, including the backpack capacity increase.
    #[must_use]
    pub const fn max_ammo(self, kind: AmmoType) -> u16 {
        let base = match kind {
            AmmoType::Bullets => 200,
            AmmoType::Shells | AmmoType::Rockets => 50,
            AmmoType::Cells => 300,
        };
        base * if self.backpack { 2 } else { 1 }
    }

    #[must_use]
    pub const fn has_backpack(self) -> bool {
        self.backpack
    }

    #[must_use]
    pub const fn powers(self) -> PlayerPowers {
        self.powers
    }

    fn apply_pickup(
        &mut self,
        pickup: DoomPickupKind,
        skill: SkillLevel,
    ) -> bool {
        let ammo_amount = |amount: u16| {
            if matches!(skill, SkillLevel::Baby | SkillLevel::Nightmare) {
                amount.saturating_mul(2)
            } else {
                amount
            }
        };
        match pickup {
            DoomPickupKind::HealthBonus => self.heal(1, 200),
            DoomPickupKind::Stimpack => self.heal(10, 100),
            DoomPickupKind::Medikit => self.heal(25, 100),
            DoomPickupKind::SoulSphere => self.heal(100, 200),
            DoomPickupKind::ArmorBonus => {
                if self.armor == 200 {
                    return false;
                }
                self.armor = (self.armor + 1).min(200);
                if self.armor_class == 0 {
                    self.armor_class = 1;
                }
                true
            }
            DoomPickupKind::GreenArmor => {
                if self.armor >= 100 {
                    return false;
                }
                self.armor = 100;
                self.armor_class = 1;
                true
            }
            DoomPickupKind::BlueArmor => {
                if self.armor >= 200 && self.armor_class == 2 {
                    return false;
                }
                self.armor = 200;
                self.armor_class = 2;
                true
            }
            DoomPickupKind::BulletClip => {
                self.add_ammo(AmmoType::Bullets, ammo_amount(10))
            }
            DoomPickupKind::BulletBox => {
                self.add_ammo(AmmoType::Bullets, ammo_amount(50))
            }
            DoomPickupKind::Shells => {
                self.add_ammo(AmmoType::Shells, ammo_amount(4))
            }
            DoomPickupKind::ShellBox => {
                self.add_ammo(AmmoType::Shells, ammo_amount(20))
            }
            DoomPickupKind::Rocket => {
                self.add_ammo(AmmoType::Rockets, ammo_amount(1))
            }
            DoomPickupKind::RocketBox => {
                self.add_ammo(AmmoType::Rockets, ammo_amount(5))
            }
            DoomPickupKind::EnergyCell => {
                self.add_ammo(AmmoType::Cells, ammo_amount(20))
            }
            DoomPickupKind::EnergyCellPack => {
                self.add_ammo(AmmoType::Cells, ammo_amount(100))
            }
            DoomPickupKind::Backpack => {
                let newly_acquired = !self.backpack;
                self.backpack = true;
                let mut changed = newly_acquired;
                for (kind, amount) in [
                    (AmmoType::Bullets, 10),
                    (AmmoType::Shells, 4),
                    (AmmoType::Rockets, 1),
                    (AmmoType::Cells, 20),
                ] {
                    changed |= self.add_ammo(kind, ammo_amount(amount));
                }
                changed
            }
            DoomPickupKind::Invulnerability => {
                self.powers.invulnerability_tics = INVULNERABILITY_TICS;
                true
            }
            DoomPickupKind::Berserk => {
                self.powers.berserk = true;
                self.heal(100, 100);
                true
            }
            DoomPickupKind::Invisibility => {
                self.powers.invisibility_tics = INVISIBILITY_TICS;
                true
            }
            DoomPickupKind::RadiationSuit => {
                self.powers.radiation_suit_tics = RADIATION_SUIT_TICS;
                true
            }
            DoomPickupKind::ComputerMap => {
                if self.powers.computer_map {
                    return false;
                }
                self.powers.computer_map = true;
                true
            }
            DoomPickupKind::LightAmplification => {
                self.powers.light_amplification_tics = LIGHT_AMPLIFICATION_TICS;
                true
            }
            DoomPickupKind::MegaSphere => {
                // TODO: Only expose DoomEdNum 83 in commercial mode once the
                // runtime receives the active game mode.
                self.health = 200;
                self.armor = 200;
                self.armor_class = 2;
                true
            }
        }
    }

    fn heal(&mut self, amount: u16, maximum: u16) -> bool {
        if self.health >= maximum {
            return false;
        }
        self.health = self.health.saturating_add(amount).min(maximum);
        true
    }

    fn add_ammo(&mut self, kind: AmmoType, amount: u16) -> bool {
        let maximum = self.max_ammo(kind);
        let ammo = self.ammo.get_mut(kind);
        let previous = *ammo;
        *ammo = previous.saturating_add(amount).min(maximum);
        *ammo > previous
    }

    fn apply_damage(&mut self, amount: u16) -> u16 {
        if amount == 0 || self.health == 0 {
            return 0;
        }
        let absorbed = match self.armor_class {
            1 => 3,
            2 => 2,
            _ => return self.apply_health_damage(amount),
        };
        let absorbed = (amount / absorbed).min(self.armor);
        self.armor -= absorbed;
        if self.armor == 0 {
            self.armor_class = 0;
        }
        self.apply_health_damage(amount - absorbed)
    }

    fn apply_health_damage(&mut self, amount: u16) -> u16 {
        let previous = self.health;
        self.health = self.health.saturating_sub(amount);
        previous - self.health
    }
}

/// A physically simulated player body. Coordinates are Doom map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerBody {
    position: MapPoint,
    feet_z: f64,
    velocity: PlayerVector,
    vertical_velocity: f64,
    yaw_radians: f64,
    grounded: bool,
    teleport_hold_seconds: f64,
    keys: [[bool; 2]; 3],
    inventory: PlayerInventory,
    power_tic_remainder: f64,
    sector_damage_tic_remainder: f64,
    partial_suit_damage_count: u8,
}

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
        if !self.is_alive() {
            return;
        }
        let elapsed = elapsed_seconds.clamp(0.0, MAX_ELAPSED_SECONDS);
        self.advance_power_timers(elapsed);
        let held = elapsed.min(self.teleport_hold_seconds);
        self.teleport_hold_seconds -= held;
        if self.teleport_hold_seconds > 0.0 || (held > 0.0 && held == elapsed) {
            return;
        }
        if elapsed == 0.0 {
            self.yaw_radians += command.yaw_delta_radians;
            return;
        }
        let mut remaining = elapsed - held;
        while remaining > 0.0 {
            let segment = remaining.min(MAX_COMMAND_SEGMENT_SECONDS);
            if self
                .update_segment(
                    level,
                    command,
                    segment,
                    command.yaw_delta_radians * (segment / elapsed),
                    after_step,
                )
                .is_break()
            {
                break;
            }
            remaining -= segment;
        }
    }

    fn update_segment<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        command: PlayerCommand,
        elapsed: f64,
        yaw_delta: f64,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.yaw_radians += yaw_delta;
        let forward = PlayerVector {
            x: self.yaw_radians.cos(),
            y: self.yaw_radians.sin(),
        };
        // Map coordinates are counter-clockwise positive, so the body's
        // right-hand side is its forward direction rotated clockwise.
        let right = PlayerVector { x: forward.y, y: -forward.x };
        let intent = forward
            .scale(command.forward.clamp(-1.0, 1.0))
            .add(right.scale(command.strafe.clamp(-1.0, 1.0)))
            .clamp_length(1.0);
        let initial_velocity = self.velocity;
        let displacement = if self.grounded {
            let terminal = intent.scale(MAX_SPEED);
            let decay = (-GROUND_DAMPING * elapsed).exp();
            let difference = initial_velocity.add(terminal.scale(-1.0));
            self.velocity = terminal.add(difference.scale(decay));
            terminal
                .scale(elapsed)
                .add(difference.scale((1.0 - decay) / GROUND_DAMPING))
        } else {
            // Airborne commands do not change horizontal momentum.
            initial_velocity.scale(elapsed)
        };
        self.advance_displacement(level, elapsed, displacement, after_step)
    }

    /// Builds a player at the level's player-one start.
    pub fn spawn(level: &RuntimeLevel) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_inventory(level, PlayerInventory::new())
    }

    /// Builds a player at the level start with inventory carried from the
    /// preceding map. Map-local keys and movement state start fresh.
    pub fn spawn_with_inventory(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
    ) -> Result<Self, PlayerSpawnError> {
        Self::spawn_with_campaign_state(level, inventory, [[false; 2]; 3])
    }

    /// Builds a player with resources and key cards carried between maps.
    pub fn spawn_with_campaign_state(
        level: &RuntimeLevel,
        inventory: PlayerInventory,
        keys: [[bool; 2]; 3],
    ) -> Result<Self, PlayerSpawnError> {
        let start = level.player_one_start();
        let sector = level
            .point_sector(start.position)
            .map_err(|_| PlayerSpawnError::OutsideLevel)?;
        let bounds =
            level.sector(sector).ok_or(PlayerSpawnError::OutsideLevel)?;
        let feet_z = bounds.floor_height + start.height;
        let body = Self {
            position: start.position,
            feet_z,
            velocity: PlayerVector::ZERO,
            vertical_velocity: 0.0,
            yaw_radians: f64::from(start.angle_degrees).to_radians(),
            grounded: true,
            teleport_hold_seconds: 0.0,
            keys,
            inventory,
            power_tic_remainder: 0.0,
            sector_damage_tic_remainder: 0.0,
            partial_suit_damage_count: 0,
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

    pub(crate) fn teleport_to(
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
        if blocking_thing_normal(
            level,
            position,
            bounds.floor_z,
            PlayerVector::ZERO,
        )
        .is_some()
            || blocking_actor_normal(
                level,
                position,
                bounds.floor_z,
                PlayerVector::ZERO,
                None,
            )
            .is_some()
        {
            return false;
        }
        // Classic map things round the yaw down to a multiple of 45 degrees.
        let yaw_radians = f64::from(angle_degrees / 45 * 45).to_radians();
        *self = Self {
            position,
            feet_z: bounds.floor_z,
            velocity: PlayerVector::ZERO,
            vertical_velocity: 0.0,
            yaw_radians,
            grounded: true,
            teleport_hold_seconds: 18.0 / 35.0,
            keys: self.keys,
            inventory: self.inventory,
            power_tic_remainder: self.power_tic_remainder,
            sector_damage_tic_remainder: self.sector_damage_tic_remainder,
            partial_suit_damage_count: self.partial_suit_damage_count,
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
        (self.position, self.feet_z + PLAYER_EYE_HEIGHT)
    }
    #[must_use]
    pub const fn position(self) -> MapPoint {
        self.position
    }
    #[must_use]
    pub const fn feet_z(self) -> f64 {
        self.feet_z
    }
    #[must_use]
    pub const fn yaw_radians(self) -> f64 {
        self.yaw_radians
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

    /// Whether this player still has health and can take part in simulation.
    #[must_use]
    pub const fn is_alive(self) -> bool {
        self.inventory.health > 0
    }

    /// Applies damage after invulnerability and armor. Returns health lost.
    pub fn apply_damage(&mut self, amount: u16) -> u16 {
        if self.inventory.powers.invulnerability_tics > 0 {
            return 0;
        }
        self.inventory.apply_damage(amount)
    }

    /// Applies Doom sector damage while standing on a damaging floor.
    pub(crate) fn advance_sector_damage(
        &mut self,
        level: &RuntimeLevel,
        elapsed_seconds: f64,
    ) -> bool {
        if !self.is_alive()
            || !elapsed_seconds.is_finite()
            || elapsed_seconds <= 0.0
        {
            self.sector_damage_tic_remainder = 0.0;
            return false;
        }
        let damage = level
            .point_sector(self.position)
            .ok()
            .and_then(|id| level.sector(id))
            .and_then(|sector| {
                (self.grounded && self.feet_z <= sector.floor_height)
                    .then_some(sector.special.damage)
                    .flatten()
            });
        let Some(damage) = damage else {
            self.sector_damage_tic_remainder = 0.0;
            return false;
        };
        if damage.ends_level && self.inventory.health <= 10 {
            return true;
        }
        let accrued =
            self.sector_damage_tic_remainder + elapsed_seconds * POWER_TIC_RATE;
        let damage_tics = (accrued / 32.0).floor() as u16;
        self.sector_damage_tic_remainder = accrued % 32.0;
        if damage_tics == 0 {
            return false;
        }
        for _ in 0..damage_tics {
            self.apply_sector_damage(damage);
            if !self.is_alive() {
                break;
            }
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

    fn advance_power_timers(&mut self, elapsed_seconds: f64) {
        let accrued_tics =
            self.power_tic_remainder + elapsed_seconds * POWER_TIC_RATE;
        let elapsed_tics = accrued_tics.floor() as u16;
        self.power_tic_remainder = accrued_tics - f64::from(elapsed_tics);
        self.inventory.powers.advance(elapsed_tics);
    }

    /// Updates feet after an accepted change to the effective floor.
    pub(crate) fn follow_floor(
        &mut self,
        previous: f64,
        opening: PositionCheck,
    ) {
        if (self.grounded && self.feet_z <= previous)
            || self.feet_z <= opening.floor_z
        {
            self.feet_z = opening.floor_z;
            self.vertical_velocity = 0.0;
            self.grounded = true;
        } else if self.feet_z + PLAYER_HEIGHT > opening.ceiling_z {
            self.feet_z = opening.ceiling_z - PLAYER_HEIGHT;
            self.vertical_velocity = self.vertical_velocity.min(0.0);
        }
    }

    /// Advances the body by elapsed seconds. Long frames use bounded collision substeps.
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
            elapsed,
            self.velocity.scale(elapsed),
            &mut |_, _, _| ControlFlow::Continue(()),
        );
    }

    fn advance_displacement<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        elapsed: f64,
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
                elapsed / f64::from(steps),
                horizontal_displacement.scale(1.0 / f64::from(steps)),
            );
            after_step(level, self, from)?;
        }
        ControlFlow::Continue(())
    }

    fn advance_step(
        &mut self,
        level: &RuntimeLevel,
        elapsed: f64,
        horizontal_delta: PlayerVector,
    ) {
        self.move_horizontally(level, horizontal_delta);
        self.vertical_velocity -= GRAVITY * elapsed;
        let Some(bounds) = check_position(level, self.position) else { return };
        self.feet_z += self.vertical_velocity * elapsed;
        if self.feet_z <= bounds.floor_z {
            self.feet_z = bounds.floor_z;
            self.vertical_velocity = 0.0;
        }
        if self.feet_z + PLAYER_HEIGHT > bounds.ceiling_z {
            self.feet_z = bounds.ceiling_z - PLAYER_HEIGHT;
            self.vertical_velocity = self.vertical_velocity.min(0.0);
        }
        // Derived from the resolved position so every horizontal path,
        // including a slide off a ledge, agrees on support.
        self.grounded = self.feet_z <= bounds.floor_z;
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
            if let Some(check) = check.filter(|check| self.can_enter(*check))
                && thing_normal.is_none()
                && actor_normal.is_none()
            {
                self.position = attempted;
                // Entering was limited to MAX_STEP_HEIGHT by `can_enter`.
                self.feet_z = self.feet_z.max(check.floor_z);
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
    /// The direction comes from the nearest point of the segment, so contact
    /// with a segment end slides around that corner instead of along the
    /// segment's own direction. Because a segment is convex, displacement
    /// perpendicular to this direction never brings the body closer to the
    /// same line.
    fn constraint_normal(
        self,
        level: &RuntimeLevel,
        line_index: usize,
    ) -> Option<PlayerVector> {
        let line = level.line(line_index)?;
        let along = offset_between(line.start, line.end);
        let length = along.length();
        let amount = segment_amount(self.position, line.start, line.end);
        let nearest = add_point(line.start, along.scale(amount));
        let offset = offset_between(nearest, self.position);
        if length == 0.0 || amount <= 0.0 || amount >= 1.0 {
            let distance = offset.length();
            return (distance > 0.0).then(|| offset.scale(1.0 / distance));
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
            && self.vertical_velocity.is_finite()
            && self.yaw_radians.is_finite()
    }
}

/// Why a [`PositionCheck`] cannot admit the player cylinder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PositionBlockReason {
    OneSided,
    ExplicitlyBlocking,
    ClosedOpening,
}

/// Geometry clearance at a potential body location.
///
/// `floor_z` and `ceiling_z` combine the containing sector with every
/// touched two-sided line, whether or not the body fits. `blocking_line` is
/// the nearest touched line that rejects the body outright; equally near
/// lines resolve to the lowest [`RuntimeLevel`] line index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionCheck {
    pub sector: RuntimeSectorId,
    pub floor_z: f64,
    pub ceiling_z: f64,
    pub blocking_line: Option<usize>,
    pub blocking_reason: Option<PositionBlockReason>,
    pub floor_constraint_line: Option<usize>,
    pub ceiling_constraint_line: Option<usize>,
}
impl PositionCheck {
    #[must_use]
    pub const fn fits(self) -> bool {
        self.blocking_line.is_none()
    }
}

/// A body's geometry for a read-only position query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionQueryInput {
    pub position: MapPoint,
    pub feet_z: f64,
    pub radius: f64,
    pub height: f64,
    /// Actor whose own collision body should be ignored, usually the mover.
    pub ignore_actor: Option<ActorId>,
}

/// Geometry, actor overlap, drop-off and linedef contact at a body position.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionQueryResult {
    pub geometry: PositionCheck,
    /// Lowest floor reached by the body radius, including the base sector.
    pub dropoff_z: f64,
    /// Linedef that supplied `dropoff_z`, if it is lower than the base floor.
    pub dropoff_line: Option<usize>,
    /// Nearest overlapping solid dynamic actor, if any.
    pub blocking_actor: Option<ActorId>,
    /// Every linedef touched by the body's horizontal radius, in index order.
    pub contacted_lines: Vec<usize>,
}

impl PositionQueryResult {
    /// Whether geometry and dynamic actors admit the body at this position.
    #[must_use]
    pub const fn fits(&self) -> bool {
        self.geometry.fits() && self.blocking_actor.is_none()
    }
}

/// A point on a three-dimensional actor trace, in map units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTracePoint {
    pub position: MapPoint,
    pub z: f64,
}

/// Dynamic actor touched by a 3D segment trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTraceHit {
    pub actor: ActorId,
    /// Distance along the trace, normalized to `0..=1`.
    pub fraction: f64,
}

/// Returns dynamic actor cylinders intersected by a 3D segment, nearest first.
/// This query only reports candidates; weapon rules and damage stay with combat.
#[must_use]
pub fn trace_actors(
    level: &RuntimeLevel,
    start: ActorTracePoint,
    end: ActorTracePoint,
    ignore_actor: Option<ActorId>,
) -> Vec<ActorTraceHit> {
    if !start.position.x.is_finite()
        || !start.position.y.is_finite()
        || !start.z.is_finite()
        || !end.position.x.is_finite()
        || !end.position.y.is_finite()
        || !end.z.is_finite()
    {
        return Vec::new();
    }
    let mut hits: Vec<_> = level
        .actors()
        .filter(|actor| Some(actor.id()) != ignore_actor)
        .filter_map(|actor| {
            segment_cylinder_fraction(
                start,
                end,
                actor.position(),
                actor.feet_z(),
                actor.radius(),
                actor.height(),
            )
            .map(|fraction| ActorTraceHit { actor: actor.id(), fraction })
        })
        .collect();
    hits.sort_unstable_by(|a, b| {
        a.fraction.total_cmp(&b.fraction).then(a.actor.cmp(&b.actor))
    });
    hits
}

fn segment_cylinder_fraction(
    start: ActorTracePoint,
    end: ActorTracePoint,
    center: MapPoint,
    feet_z: f64,
    radius: f64,
    height: f64,
) -> Option<f64> {
    let dx = end.position.x - start.position.x;
    let dy = end.position.y - start.position.y;
    let fx = start.position.x - center.x;
    let fy = start.position.y - center.y;
    let a = dx * dx + dy * dy;
    let c = fx * fx + fy * fy - radius * radius;
    let (horizontal_min, horizontal_max) = if a == 0.0 {
        if c > 0.0 { return None } else { (0.0, 1.0) }
    } else {
        let b = 2.0 * (fx * dx + fy * dy);
        let discriminant = b * b - 4.0 * a * c;
        if discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        let first = (-b - root) / (2.0 * a);
        let second = (-b + root) / (2.0 * a);
        (first, second)
    };
    let dz = end.z - start.z;
    let (vertical_min, vertical_max) = if dz == 0.0 {
        if start.z < feet_z || start.z > feet_z + height {
            return None;
        }
        (0.0, 1.0)
    } else {
        let first = (feet_z - start.z) / dz;
        let second = (feet_z + height - start.z) / dz;
        (first.min(second), first.max(second))
    };
    let first = horizontal_min.max(vertical_min).max(0.0);
    let last = horizontal_max.min(vertical_max).min(1.0);
    (first <= last).then_some(first)
}

/// Checks a body against map geometry and live dynamic actor bodies without
/// changing either. `None` means the point lies outside map topology or the
/// query bounds are invalid.
#[must_use]
pub fn query_position(
    level: &RuntimeLevel,
    input: PositionQueryInput,
) -> Option<PositionQueryResult> {
    if !input.position.x.is_finite()
        || !input.position.y.is_finite()
        || !input.feet_z.is_finite()
        || !input.radius.is_finite()
        || input.radius <= 0.0
        || !input.height.is_finite()
        || input.height <= 0.0
    {
        return None;
    }
    let candidates = level.line_candidates(
        MapPoint {
            x: input.position.x - input.radius,
            y: input.position.y - input.radius,
        },
        MapPoint {
            x: input.position.x + input.radius,
            y: input.position.y + input.radius,
        },
    );
    let sector = level.point_sector(input.position).ok()?;
    let base = level.sector(sector)?;
    let mut geometry = PositionCheck {
        sector,
        floor_z: base.floor_height,
        ceiling_z: base.ceiling_height,
        blocking_line: None,
        blocking_reason: None,
        floor_constraint_line: None,
        ceiling_constraint_line: None,
    };
    let mut nearest_blocking_line = f64::INFINITY;
    let mut dropoff_z = base.floor_height;
    let mut dropoff_line = None;
    let mut contacted_lines = Vec::new();
    for index in candidates {
        let line = level.line(index)?;
        let distance =
            point_segment_distance(input.position, line.start, line.end);
        if distance >= input.radius - CONTACT_TOLERANCE {
            continue;
        }
        contacted_lines.push(index);
        let reason = match line_opening(level, line) {
            Err(reason) => Some(reason),
            Ok((floor, ceiling)) => {
                if floor > geometry.floor_z {
                    geometry.floor_z = floor;
                    geometry.floor_constraint_line = Some(index);
                }
                if ceiling < geometry.ceiling_z {
                    geometry.ceiling_z = ceiling;
                    geometry.ceiling_constraint_line = Some(index);
                }
                (ceiling - floor < input.height)
                    .then_some(PositionBlockReason::ClosedOpening)
            }
        };
        if let Some(reason) = reason
            && distance < nearest_blocking_line
        {
            nearest_blocking_line = distance;
            geometry.blocking_line = Some(index);
            geometry.blocking_reason = Some(reason);
        }
        if let (Some(front), Some(back)) = (line.front, line.back) {
            let front_floor = level.sector(front)?.floor_height;
            let back_floor = level.sector(back)?.floor_height;
            let adjacent_drop = front_floor.min(back_floor);
            if adjacent_drop < dropoff_z {
                dropoff_z = adjacent_drop;
                dropoff_line = Some(index);
            }
        }
    }
    let vertical_top = input.feet_z + input.height;
    let blocking_actor = level
        .actors()
        .filter(|actor| {
            actor.is_solid() && Some(actor.id()) != input.ignore_actor
        })
        .filter(|actor| {
            input.feet_z < actor.feet_z() + actor.height()
                && actor.feet_z() < vertical_top
        })
        .filter_map(|actor| {
            let dx = input.position.x - actor.position().x;
            let dy = input.position.y - actor.position().y;
            let distance_squared = dx * dx + dy * dy;
            let radius =
                (input.radius + actor.radius() - CONTACT_TOLERANCE).max(0.0);
            (distance_squared < radius * radius)
                .then_some((distance_squared, actor.id()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id);
    Some(PositionQueryResult {
        geometry,
        dropoff_z,
        dropoff_line,
        blocking_actor,
        contacted_lines,
    })
}

/// Checks collision without changing the level or player. `None` means the destination is outside topology.
#[must_use]
pub fn check_position(
    level: &RuntimeLevel,
    position: MapPoint,
) -> Option<PositionCheck> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return None;
    }
    let candidates = level.line_candidates(
        MapPoint {
            x: position.x - PLAYER_RADIUS,
            y: position.y - PLAYER_RADIUS,
        },
        MapPoint {
            x: position.x + PLAYER_RADIUS,
            y: position.y + PLAYER_RADIUS,
        },
    );
    check_position_with_lines(level, position, candidates.into_iter())
}

fn check_position_with_lines(
    level: &RuntimeLevel,
    position: MapPoint,
    lines: impl Iterator<Item = usize>,
) -> Option<PositionCheck> {
    let sector = level.point_sector(position).ok()?;
    let base = level.sector(sector)?;
    let mut result = PositionCheck {
        sector,
        floor_z: base.floor_height,
        ceiling_z: base.ceiling_height,
        blocking_line: None,
        blocking_reason: None,
        floor_constraint_line: None,
        ceiling_constraint_line: None,
    };
    let mut nearest_blocking = f64::INFINITY;
    for index in lines {
        let line = level.line(index)?;
        let distance = point_segment_distance(position, line.start, line.end);
        if distance >= PLAYER_RADIUS - CONTACT_TOLERANCE {
            continue;
        }
        let reason = match line_opening(level, line) {
            Err(reason) => Some(reason),
            Ok((floor, ceiling)) => {
                if floor > result.floor_z {
                    result.floor_z = floor;
                    result.floor_constraint_line = Some(index);
                }
                if ceiling < result.ceiling_z {
                    result.ceiling_z = ceiling;
                    result.ceiling_constraint_line = Some(index);
                }
                (ceiling - floor < PLAYER_HEIGHT)
                    .then_some(PositionBlockReason::ClosedOpening)
            }
        };
        if let Some(reason) = reason
            && distance < nearest_blocking
        {
            nearest_blocking = distance;
            result.blocking_line = Some(index);
            result.blocking_reason = Some(reason);
        }
    }
    Some(result)
}

/// Vertical opening `(floor, ceiling)` through a line, or why none exists.
fn line_opening(
    level: &RuntimeLevel,
    line: &RuntimeLine,
) -> Result<(f64, f64), PositionBlockReason> {
    let (Some(front), Some(back)) = (line.front, line.back) else {
        return Err(PositionBlockReason::OneSided);
    };
    if line.flags & BLOCKING_LINE != 0 {
        return Err(PositionBlockReason::ExplicitlyBlocking);
    }
    let (Some(front), Some(back)) = (level.sector(front), level.sector(back))
    else {
        return Err(PositionBlockReason::ClosedOpening);
    };
    Ok((
        front.floor_height.max(back.floor_height),
        front.ceiling_height.min(back.ceiling_height),
    ))
}

/// Unit direction from an overlapping solid map Thing toward the attempted
/// player position. Its circle bounds come from the Doom object definition.
fn blocking_thing_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
) -> Option<PlayerVector> {
    let candidates = level.thing_candidates(
        MapPoint {
            x: position.x - PLAYER_RADIUS,
            y: position.y - PLAYER_RADIUS,
        },
        MapPoint {
            x: position.x + PLAYER_RADIUS,
            y: position.y + PLAYER_RADIUS,
        },
    );
    let player_top = feet_z + PLAYER_HEIGHT;
    for thing in candidates {
        let Some(appearance) =
            doom_thing_appearance(thing.type_id).filter(|appearance| {
                appearance.blocking
                    && appearance.blocking_radius > 0
                    && appearance.blocking_height > 0
            })
        else {
            continue;
        };
        let Some(sector) = level.sector(thing.sector) else { continue };
        let object_bottom = match appearance.spawn_height {
            DoomThingSpawnHeight::Floor => sector.floor_height + thing.height,
            DoomThingSpawnHeight::Ceiling { object_height } => {
                sector.ceiling_height - f64::from(object_height) - thing.height
            }
        };
        let object_top = object_bottom + f64::from(appearance.blocking_height);
        if object_bottom > player_top || object_top < feet_z {
            continue;
        }

        let offset = offset_between(thing.position, position);
        let distance = offset.length();
        let combined_radius =
            PLAYER_RADIUS + f64::from(appearance.blocking_radius);
        if distance >= combined_radius - CONTACT_TOLERANCE {
            continue;
        }
        if distance > 0.0 {
            return Some(offset.scale(1.0 / distance));
        }
        let displacement_length = displacement.length();
        return Some(if displacement_length > 0.0 {
            displacement.scale(-1.0 / displacement_length)
        } else {
            PlayerVector::ZERO
        });
    }
    None
}

/// Unit direction away from an overlapping solid dynamic actor.
fn blocking_actor_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
    ignore: Option<ActorId>,
) -> Option<PlayerVector> {
    let query = query_position(
        level,
        PositionQueryInput {
            position,
            feet_z,
            radius: PLAYER_RADIUS,
            height: PLAYER_HEIGHT,
            ignore_actor: ignore,
        },
    )?;
    let id = query.blocking_actor?;
    let actor = level.actor(id)?;
    let offset = offset_between(actor.position(), position);
    let distance = offset.length();
    if distance > 0.0 {
        Some(offset.scale(1.0 / distance))
    } else {
        let length = displacement.length();
        Some(if length > 0.0 {
            displacement.scale(-1.0 / length)
        } else {
            PlayerVector { x: 1.0, y: 0.0 }
        })
    }
}

fn add_point(point: MapPoint, vector: PlayerVector) -> MapPoint {
    MapPoint { x: point.x + vector.x, y: point.y + vector.y }
}
fn offset_between(from: MapPoint, to: MapPoint) -> PlayerVector {
    PlayerVector { x: to.x - from.x, y: to.y - from.y }
}
/// Position of the segment point nearest to `point`, as a `0..=1` fraction.
fn segment_amount(point: MapPoint, start: MapPoint, end: MapPoint) -> f64 {
    let segment = offset_between(start, end);
    let length_squared = segment.dot(segment);
    if length_squared == 0.0 {
        return 0.0;
    }
    (offset_between(start, point).dot(segment) / length_squared).clamp(0.0, 1.0)
}
fn point_segment_distance(
    point: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> f64 {
    let amount = segment_amount(point, start, end);
    let nearest = add_point(start, offset_between(start, end).scale(amount));
    offset_between(nearest, point).length()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerSpawnError {
    OutsideLevel,
    InsufficientClearance,
}

#[cfg(test)]
mod tests;
