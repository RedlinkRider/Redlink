//! Line specials, the sector movers they start, and sector light effects.
//!
//! Movers and lights advance in fixed steps at a configurable
//! [`SimulationRate`] while
//! the player body keeps elapsed-time integration. Presentation reads plane
//! heights interpolated between the last two steps, so motion is smooth at
//! any frame rate without making rendering part of the simulation.

mod action;
mod activation;
mod boom;
mod ceiling;
mod clock;
mod doom;
mod door;
mod floor;
mod light;
mod platform;
mod switch;
mod use_line;

use std::collections::{BTreeMap, BTreeSet};

use crate::compat::{CompatibilityProfile, GameFamily};
use crate::level::{RuntimeLevel, RuntimeSectorId, SightBody};
use crate::player::{
    PLAYER_HEIGHT, PlayerBody, PositionCheck, PositionQueryInput, WeaponAttack,
    check_position, query_position,
};
use door::{Door, DoorStatus};
use floor::FloorMover;
use light::SectorLights;
use redlink_definitions::actors::BossDeathEffect;
use redlink_resources::MapFormat;
use switch::Switches;
use use_line::{UseTarget, find_use_target};

pub use action::{
    ActionFamily, Activation, ActiveDoorUse, CeilingAction, DoorAction,
    DoorKind, ExitKind, FloorAction, KeyColor, KeyItem, KeyLock, LightAction,
    LightEffect, LineAction, LineActivator, LineSpecial, PlatformAction,
    SectorDamage, SectorSpecial, SectorTarget, StairAction, SuitProtection,
    TimedDoor, Trigger,
};
pub(crate) use clock::FixedStepClock;
pub use clock::SimulationRate;
pub use door::DoorPhase;
pub use platform::PlatformPhase;
pub use use_line::USE_RANGE;

/// The small part of an occupant that moving sector planes need to observe.
///
/// Keep mover collision independent of player inventory, input, and action
/// state. Implementations may also move the occupant when a floor carries it.
trait MoverOccupant {
    fn position(&self) -> crate::level::MapPoint;

    fn feet_z(&self) -> f64;

    fn is_alive(&self) -> bool;

    fn opening(&self, level: &RuntimeLevel) -> Option<PositionCheck>;

    fn standing_height(&self) -> f64;

    fn follow_floor(&mut self, previous_floor: f64, opening: PositionCheck);

    /// Damages the occupant, from a monster standing at `attacker` if any.
    fn take_damage(
        &mut self,
        amount: u16,
        attacker: Option<crate::level::MapPoint>,
    );

    fn health(&self) -> u16;

    /// Adds a push in map units per tic to the occupant's movement.
    fn thrust(&mut self, push: [f64; 2]);

    fn launch(&mut self, rise: f64);

    fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut crate::random::GameplayRandom,
    ) -> Option<crate::player::WeaponAttack>;

    /// Fades the pain and pickup flashes by one tic.
    fn fade_flashes(&mut self);

    /// Applies the special of the sector stood on for one world tic. Returns
    /// whether to exit the level.
    fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool;

    fn angle_degrees(&self) -> f64;

    /// Slope of the view for shots autoaim finds no target for.
    fn aim_slope(&self) -> f64;

    /// Turns to face `angle_degrees`, as the chainsaw pulls the player.
    fn set_angle_degrees(&mut self, angle_degrees: f64);

    /// Lunges forward on the next tic, as a chainsaw hit pulls the player.
    fn lunge(&mut self);

    fn is_invisible(&self) -> bool;

    fn take_weapon_noise(&mut self) -> bool;
}

impl MoverOccupant for PlayerBody {
    fn aim_slope(&self) -> f64 {
        PlayerBody::aim_slope(self)
    }

    fn position(&self) -> crate::level::MapPoint {
        PlayerBody::position(*self)
    }

    fn feet_z(&self) -> f64 {
        PlayerBody::feet_z(*self)
    }

    fn is_alive(&self) -> bool {
        PlayerBody::is_alive(*self)
    }

    fn opening(&self, level: &RuntimeLevel) -> Option<PositionCheck> {
        check_position(level, self.position())
    }

    fn standing_height(&self) -> f64 {
        PLAYER_HEIGHT
    }

    fn follow_floor(&mut self, previous_floor: f64, opening: PositionCheck) {
        PlayerBody::follow_floor(self, previous_floor, opening);
    }

    fn take_damage(
        &mut self,
        amount: u16,
        attacker: Option<crate::level::MapPoint>,
    ) {
        self.apply_damage_from(amount, attacker);
    }

    fn health(&self) -> u16 {
        self.inventory().health()
    }

    fn thrust(&mut self, push: [f64; 2]) {
        PlayerBody::thrust(self, push);
    }

    fn launch(&mut self, rise: f64) {
        PlayerBody::launch(self, rise);
    }

    fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut crate::random::GameplayRandom,
    ) -> Option<crate::player::WeaponAttack> {
        PlayerBody::step_weapon(self, level_tics, random)
    }

    fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool {
        PlayerBody::sector_tic(self, level)
    }

    fn fade_flashes(&mut self) {
        if self.is_alive() {
            self.damage_count = self.damage_count.saturating_sub(1);
            self.bonus_count = self.bonus_count.saturating_sub(1);
        }
    }

    fn angle_degrees(&self) -> f64 {
        self.yaw_radians().to_degrees()
    }

    fn set_angle_degrees(&mut self, angle_degrees: f64) {
        self.set_yaw_radians(angle_degrees.to_radians());
    }

    fn lunge(&mut self) {
        Self::lunge(self);
    }

    fn is_invisible(&self) -> bool {
        self.inventory().powers().invisibility_tics() > 0
    }

    fn take_weapon_noise(&mut self) -> bool {
        PlayerBody::take_weapon_noise(self)
    }
}

const CRUSH_DAMAGE: u16 = 10;
const CRUSH_DAMAGE_TICS: f64 = 4.0;

fn crusher_damage_due(remainder: &mut f64, rate: SimulationRate) -> bool {
    let tics = *remainder + rate.step_seconds() * 35.0;
    if tics < CRUSH_DAMAGE_TICS {
        *remainder = tics;
        false
    } else {
        *remainder = tics % CRUSH_DAMAGE_TICS;
        true
    }
}

/// Damages living occupants whose height no longer fits the moving sector.
fn damage_crushed_occupants<O: MoverOccupant>(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&mut O>,
) {
    let Some(bounds) = level.sector(sector) else { return };
    let floor = bounds.floor_height;
    let ceiling = bounds.ceiling_height;
    let clearance = ceiling - floor;
    if let Some(occupant) = occupant
        && occupant.is_alive()
        && level.point_sector(occupant.position()).ok() == Some(sector)
        && (occupant.feet_z() < floor
            || occupant.feet_z() + occupant.standing_height() > ceiling)
    {
        occupant.take_damage(CRUSH_DAMAGE, None);
    }
    let actors: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.is_alive()
                && level.point_sector(actor.position()).ok() == Some(sector)
                && (actor.feet_z() < floor
                    || actor.feet_z() + actor.height() > ceiling
                    || actor.height() > clearance)
        })
        .map(|actor| actor.id())
        .collect();
    for actor in actors {
        level.damage_actor(actor, CRUSH_DAMAGE, None);
    }
}

fn has_crushed_occupants<O: MoverOccupant>(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&O>,
) -> bool {
    let Some(bounds) = level.sector(sector) else { return false };
    let floor = bounds.floor_height;
    let ceiling = bounds.ceiling_height;
    let clearance = ceiling - floor;
    occupant.is_some_and(|occupant| {
        occupant.is_alive()
            && level.point_sector(occupant.position()).ok() == Some(sector)
            && (occupant.feet_z() < floor
                || occupant.feet_z() + occupant.standing_height() > ceiling)
    }) || level.actors().any(|actor| {
        actor.is_alive()
            && level.point_sector(actor.position()).ok() == Some(sector)
            && (actor.feet_z() < floor
                || actor.feet_z() + actor.height() > ceiling
                || actor.height() > clearance)
    })
}

/// Whether solid actors whose bodies occupy `sector` still fit after its
/// current plane change.
fn actors_fit_sector(level: &RuntimeLevel, sector: RuntimeSectorId) -> bool {
    level.actors().filter(|actor| actor.is_solid()).all(|actor| {
        if level.point_sector(actor.position()).ok() != Some(sector) {
            return true;
        }
        query_position(
            level,
            PositionQueryInput {
                position: actor.position(),
                feet_z: actor.feet_z(),
                radius: actor.radius(),
                height: actor.height(),
                ignore_actor: Some(actor.id()),
                missile: false,
            },
        )
        .is_some_and(|query| {
            query.geometry.fits()
                && query.geometry.ceiling_z
                    - actor.feet_z().max(query.geometry.floor_z)
                    >= actor.height()
        })
    })
}

/// Carries grounded actors standing on a floor that advanced successfully:
/// corpses and items too, as `P_ThingHeightClip` moves every thing in the
/// blockmap. Missiles and effects outside it stay.
fn carry_actors_with_floor(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    previous_floor: f64,
) {
    let Some(next_floor) = level.sector(sector).map(|state| state.floor_height)
    else {
        return;
    };
    if next_floor == previous_floor {
        return;
    }
    let ids: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.grounded()
                && actor.state().is_none_or(|state| {
                    let flags = state.definition().flags;
                    !flags.missile && !flags.no_blockmap
                })
        })
        .filter(|actor| {
            level.point_sector(actor.position()).ok() == Some(sector)
        })
        .filter(|actor| actor.feet_z() == previous_floor)
        .map(|actor| (actor.id(), actor.position()))
        .collect();
    for (id, position) in ids {
        level.set_actor_pose(id, position, next_floor);
    }
}

/// Seconds in `count` classic 35 Hz tics.
fn tics(count: u32) -> f64 {
    f64::from(count) / 35.0
}

fn doom_rules(format: MapFormat, profile: CompatibilityProfile) -> bool {
    format == MapFormat::Doom && profile.game == GameFamily::Doom
}

/// Decode a line-special number under the map format and compatibility profile.
#[must_use]
pub fn decode_line_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> LineSpecial {
    if raw == 0 {
        return LineSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return LineSpecial::unknown(raw);
    }
    if profile.has_generalized_specials() && boom::is_generalized_line(raw) {
        boom::line_special(raw)
    } else {
        doom::line_special(raw, profile)
    }
}

/// Decode a sector-special number under the map format and compatibility profile.
#[must_use]
pub fn decode_sector_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> SectorSpecial {
    if raw == 0 {
        return SectorSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return SectorSpecial { raw, recognized: false, ..SectorSpecial::NONE };
    }
    if profile.has_generalized_specials() && raw >= 32 {
        boom::sector_special(raw)
    } else {
        doom::sector_special(raw)
    }
}

#[cfg(test)]
#[path = "tests/decode.rs"]
mod decode_tests;

/// Result of one use action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseOutcome {
    /// No line lies within reach.
    Nothing,
    /// A wall or closed opening is in the way.
    Blocked { line: usize },
    /// A manual door started moving.
    DoorStarted { line: usize, sector: RuntimeSectorId },
    /// A manual door that was already moving changed course.
    DoorReversed { line: usize, sector: RuntimeSectorId },
    /// A switch started doors in `count` tagged sectors.
    DoorsStarted { line: usize, count: usize },
    /// An action started floors in `count` tagged sectors.
    FloorsStarted { line: usize, count: usize },
    /// An action started ceilings in `count` tagged sectors.
    CeilingsStarted { line: usize, count: usize },
    /// A platform action started in `count` tagged sectors.
    PlatformsStarted { line: usize, count: usize },
    /// An eligible light action ran, including a switch with no targets.
    LightActionTriggered { line: usize },
    /// The level requested a normal or secret exit.
    ExitRequested { line: usize, kind: ExitKind },
    /// The action applied but every target was busy, absent or unusable.
    NoEffect { line: usize },
    /// The special cannot be used from the back of its line.
    WrongSide { line: usize },
    /// The special fires on crossing or shooting, not on use.
    NotUseActivated { line: usize },
    /// The player lacks a key required by this door.
    Locked { line: usize, lock: KeyLock },
    /// A manual door has no back sector or no neighbouring ceiling.
    InvalidDoor { line: usize },
    /// The special is defined but its action is not implemented.
    Unsupported { line: usize, special: i32 },
    /// The active compatibility profile does not define the special.
    Unknown { line: usize, special: i32 },
}

/// Sectors an implemented action can move, by sector index.
///
/// Render geometry must exist for every configuration these sectors can
/// reach, including spans that have zero height when the map loads; pass
/// this set to the renderer when building the map mesh.
#[must_use]
pub fn movable_sectors(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut moving = BTreeSet::new();
    let mut changing_surfaces = None;
    for tag in level.boss_death_tags() {
        moving.extend(
            level.tagged_sectors(i32::from(tag)).map(RuntimeSectorId::index),
        );
    }
    for line in level.lines() {
        let Some(trigger) = line.special.trigger else { continue };
        if line.special.action == LineAction::Donut {
            for hole in level.tagged_sectors(line.tag) {
                if let Some((ring, _)) = floor::donut_sectors(level, hole) {
                    moving.extend([hole.index(), ring.index()]);
                }
            }
            continue;
        }
        if let LineAction::Ceiling(action) = line.special.action {
            if action != CeilingAction::Stop
                && (trigger.by_classic_player_crossing()
                    || (trigger.activation == Activation::Switch
                        && trigger.players))
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        if let LineAction::Stairs(_) = line.special.action {
            if trigger.by_classic_player_crossing()
                || (trigger.activation == Activation::Switch && trigger.players)
            {
                let changing = changing_surfaces
                    .get_or_insert_with(|| changing_floor_surfaces(level));
                floor::collect_stair_sectors(
                    level,
                    line.tag,
                    changing,
                    &mut moving,
                );
            }
            continue;
        }
        if let LineAction::Floor(_) = line.special.action {
            if trigger.by_classic_player_crossing()
                || trigger.by_classic_shot(LineActivator::Player)
                || (trigger.activation == Activation::Switch && trigger.players)
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        if let LineAction::Platform(action) = line.special.action {
            if !matches!(action, PlatformAction::Stop)
                && (trigger.by_classic_player_crossing()
                    || trigger.by_classic_shot(LineActivator::Player)
                    || (trigger.activation == Activation::Switch
                        && trigger.players))
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        let LineAction::Door(door) = line.special.action else { continue };
        match (trigger.activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                moving.extend(line.back.map(RuntimeSectorId::index));
            }
            (Activation::Switch, SectorTarget::Tagged) => moving.extend(
                level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
            ),
            (Activation::Walk, SectorTarget::Tagged)
                if trigger.by_classic_player_crossing() =>
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            (Activation::Gun, SectorTarget::Tagged)
                if trigger.by_classic_shot(LineActivator::Player) =>
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            _ => {}
        }
    }
    moving
}

/// Texels per tic each front sidedef scrolls, by decoded sidedef index, for
/// the lines whose action scrolls their wall.
#[must_use]
pub fn scrolling_sides(level: &RuntimeLevel) -> BTreeMap<usize, u32> {
    let mut sides = BTreeMap::<usize, u32>::new();
    let Some(map) = level.source_map() else { return sides };
    for (decoded, line) in map.linedefs().zip(level.lines()) {
        if let (Some(side), LineAction::ScrollWall { texels_per_tic }) =
            (decoded.front, line.special.action)
        {
            let rate = sides.entry(side).or_default();
            *rate = rate.saturating_add(u32::from(texels_per_tic));
        }
    }
    sides
}

/// Sectors whose rendered floor flats can change during play.
#[must_use]
pub fn changing_floor_surfaces(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut sectors = BTreeSet::new();
    for line in level.lines() {
        if line.special.action == LineAction::Donut {
            sectors.extend(level.tagged_sectors(line.tag).filter_map(|hole| {
                floor::donut_sectors(level, hole).map(|(ring, _)| ring.index())
            }));
        }
        if matches!(
            line.special.action,
            LineAction::Platform(
                PlatformAction::RaiseByAndChange { .. }
                    | PlatformAction::RaiseToNextAndChange
            ) | LineAction::Floor(
                FloorAction::RaiseByAndCopyFront { .. }
                    | FloorAction::LowerToLowestAndCopyNeighbour
            )
        ) {
            sectors.extend(
                level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
            );
        }
    }
    sectors
}

/// The doors timed-door sector specials schedule at level start.
fn timed_doors(
    level: &RuntimeLevel,
    rate: SimulationRate,
) -> BTreeMap<RuntimeSectorId, Door> {
    level
        .sectors()
        .enumerate()
        .filter_map(|(index, sector)| {
            let timed = sector.special.timed_door?;
            let id = level.sector_id(index)?;
            let action = doom::timed_door();
            Some((id, Door::timed(level, id, timed, action, rate)?))
        })
        .collect()
}

/// Active sector movers for one level.
#[derive(Clone, Debug)]
pub struct SectorMovers {
    clock: FixedStepClock,
    doors: BTreeMap<RuntimeSectorId, Door>,
    ceilings: BTreeMap<RuntimeSectorId, ceiling::CeilingMover>,
    floors: BTreeMap<RuntimeSectorId, FloorMover>,
    platforms: BTreeMap<RuntimeSectorId, platform::PlatformMover>,
    platform_random: u32,
    lights: SectorLights,
    switches: Switches,
    exit: Option<ExitKind>,
    /// Fixed steps taken since the level started.
    steps: u64,
    /// `[floor, ceiling]` for every sector before the latest step.
    previous_planes: Vec<[f64; 2]>,
}

impl SectorMovers {
    #[must_use]
    pub fn new(level: &RuntimeLevel, rate: SimulationRate) -> Self {
        Self {
            clock: FixedStepClock::new(rate),
            doors: timed_doors(level, rate),
            ceilings: BTreeMap::new(),
            floors: BTreeMap::new(),
            platforms: BTreeMap::new(),
            platform_random: 0xA341_316C,
            lights: SectorLights::new(level, rate),
            switches: Switches::default(),
            exit: None,
            steps: 0,
            previous_planes: level
                .sectors()
                .map(|sector| [sector.floor_height, sector.ceiling_height])
                .collect(),
        }
    }

    #[must_use]
    pub const fn rate(&self) -> SimulationRate {
        self.clock.rate()
    }

    /// Simulated time since the level started, in whole fixed steps.
    /// Classic texture animation is timed by it.
    #[must_use]
    pub fn level_seconds(&self) -> f64 {
        self.steps as f64 * self.clock.rate().step_seconds()
    }

    /// Completed classic tics of level time at the configured step rate.
    #[must_use]
    pub fn level_tics(&self) -> u32 {
        (self.steps as f64 * 35.0 / self.rate().hz()).floor() as u32
    }

    /// Whether a press has exchanged the switch texture of `line`, a
    /// linedef index. Repeatable switches change back after one second.
    #[must_use]
    pub fn switch_toggled(&self, line: usize) -> bool {
        self.switches.is_toggled(line)
    }

    /// Number of movers currently changing sector state.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.doors.len()
            + self.ceilings.len()
            + self.floors.len()
            + self.platforms.len()
    }

    /// Phase of the door moving `sector`, if one is active.
    #[must_use]
    pub fn door_phase(&self, sector: RuntimeSectorId) -> Option<DoorPhase> {
        self.doors.get(&sector).map(|door| door.phase)
    }

    /// Phase of the platform moving `sector`, including a stopped platform.
    #[must_use]
    pub fn platform_phase(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<PlatformPhase> {
        self.platforms.get(&sector).map(|platform| platform.phase)
    }

    /// Whether this sector's floor plane can accept another floor mover.
    pub(super) fn floor_slot_available(
        &self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
    ) -> bool {
        !self.floors.contains_key(&sector)
            && !self.platforms.contains_key(&sector)
            && (!level.profile().shares_sector_mover_slot()
                || (!self.doors.contains_key(&sector)
                    && !self.ceilings.contains_key(&sector)))
    }

    pub(super) fn ceiling_slot_available(
        &self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
    ) -> bool {
        !self.doors.contains_key(&sector)
            && !self.door_slot_conflicts(level, sector)
    }

    fn door_slot_conflicts(
        &self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
    ) -> bool {
        self.ceilings.contains_key(&sector)
            || (level.profile().shares_sector_mover_slot()
                && (self.floors.contains_key(&sector)
                    || self.platforms.contains_key(&sector)))
    }

    /// Consumes the first exit requested since the last call.
    pub fn take_exit_request(&mut self) -> Option<ExitKind> {
        self.exit.take()
    }

    /// Performs the player's use action against the nearest line ahead.
    pub fn use_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &PlayerBody,
    ) -> UseOutcome {
        match find_use_target(level, body) {
            UseTarget::Nothing => UseOutcome::Nothing,
            UseTarget::Blocked { line } => UseOutcome::Blocked { line },
            UseTarget::Special { line, front_side } => {
                self.activate_use(level, line, front_side, body)
            }
        }
    }

    /// Performs the player's use action on `line` from its front side,
    /// wherever the player stands.
    pub fn use_line_from_front(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        body: &PlayerBody,
    ) -> UseOutcome {
        self.activate_use(level, line, true, body)
    }

    fn use_manual_door(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let Some(sector) = level.line(line).and_then(|line| line.back) else {
            return UseOutcome::InvalidDoor { line };
        };
        if self.door_slot_conflicts(level, sector) {
            return UseOutcome::NoEffect { line };
        }
        if let Some(door) = self.doors.get_mut(&sector) {
            match action.reuse {
                ActiveDoorUse::Reverse => door.reverse(),
                ActiveDoorUse::Restart => {
                    door.action = action;
                    door.phase = match action.kind {
                        DoorKind::OpenWaitClose | DoorKind::OpenStay => {
                            DoorPhase::Opening
                        }
                        DoorKind::CloseWaitOpen | DoorKind::CloseStay => {
                            DoorPhase::Closing
                        }
                    };
                }
                ActiveDoorUse::Ignore => return UseOutcome::NoEffect { line },
            }
            return UseOutcome::DoorReversed { line, sector };
        }
        let Some(door) = Door::start(level, sector, action) else {
            return UseOutcome::InvalidDoor { line };
        };
        self.doors.insert(sector, door);
        UseOutcome::DoorStarted { line, sector }
    }

    /// Opens the manual door of a line a monster walked into. Monsters never
    /// close doors: they reopen a closing door and leave any other active
    /// door alone.
    fn open_door_for_monster(&mut self, level: &RuntimeLevel, line: usize) {
        let Some(line) = level.line(line) else { return };
        let (LineAction::Door(action), Some(sector)) =
            (line.special.action, line.back)
        else {
            return;
        };
        if let Some(door) = self.doors.get_mut(&sector) {
            if door.phase == DoorPhase::Closing {
                door.phase = DoorPhase::Opening;
            }
            return;
        }
        if self.door_slot_conflicts(level, sector) {
            return;
        }
        if let Some(door) = Door::start(level, sector, action) {
            self.doors.insert(sector, door);
        }
    }

    /// Starts `action` in every idle sector the line's tag selects.
    fn start_tagged_doors(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let tag = level.line(line).map_or(0, |line| line.tag);
        let count = self.start_doors_by_tag(level, tag, action);
        if count == 0 {
            UseOutcome::NoEffect { line }
        } else {
            UseOutcome::DoorsStarted { line, count }
        }
    }

    /// Starts `action` in every idle sector tagged `tag`.
    fn start_doors_by_tag(
        &mut self,
        level: &RuntimeLevel,
        tag: i32,
        action: DoorAction,
    ) -> usize {
        let mut count = 0;
        for sector in level.tagged_sectors(tag) {
            if !self.ceiling_slot_available(level, sector) {
                continue;
            }
            if let Some(door) = Door::start(level, sector, action) {
                self.doors.insert(sector, door);
                count += 1;
            }
        }
        count
    }

    /// Starts what the death of a map's last boss does.
    fn start_boss_death(
        &mut self,
        level: &mut RuntimeLevel,
        effect: BossDeathEffect,
    ) {
        match effect {
            BossDeathEffect::LowerFloorToLowest { tag } => {
                self.start_floors_by_tag(
                    level,
                    i32::from(tag),
                    FloorAction::LowerToLowest,
                );
            }
            BossDeathEffect::RaiseFloorByLowerTexture { tag } => {
                self.start_floors_by_tag(
                    level,
                    i32::from(tag),
                    FloorAction::RaiseByLowerTexture,
                );
            }
            BossDeathEffect::OpenDoor { tag } => {
                self.start_doors_by_tag(
                    level,
                    i32::from(tag),
                    doom::keen_death_door(),
                );
            }
            BossDeathEffect::BlazeOpenDoor { tag } => {
                self.start_doors_by_tag(
                    level,
                    i32::from(tag),
                    doom::boss_death_door(),
                );
            }
            BossDeathEffect::ExitLevel => {
                self.exit.get_or_insert(ExitKind::Normal);
            }
        }
    }

    /// Advances movers and light effects by the fixed steps that fit in
    /// `elapsed_seconds`.
    ///
    /// The occupant can stop a closing door or be carried by a moving floor.
    pub fn advance(
        &mut self,
        level: &mut RuntimeLevel,
        body: Option<&mut PlayerBody>,
        elapsed_seconds: f64,
    ) {
        self.advance_with_occupant(level, body, elapsed_seconds);
    }

    fn advance_with_occupant<O: MoverOccupant>(
        &mut self,
        level: &mut RuntimeLevel,
        mut occupant: Option<&mut O>,
        elapsed_seconds: f64,
    ) {
        let rate = self.clock.rate();
        for _ in 0..self.clock.advance(elapsed_seconds) {
            self.previous_planes.clear();
            self.previous_planes.extend(
                level
                    .sectors()
                    .map(|sector| [sector.floor_height, sector.ceiling_height]),
            );
            if let Some(occupant) = occupant.as_deref_mut() {
                occupant.fade_flashes();
                if occupant.sector_tic(level) {
                    self.exit.get_or_insert(ExitKind::Normal);
                }
                self.fire_weapon(level, occupant);
            }
            let player = occupant
                .as_deref()
                .filter(|occupant| occupant.is_alive())
                .map(|occupant| SightBody {
                    position: occupant.position(),
                    feet_z: occupant.feet_z(),
                    height: occupant.standing_height(),
                });
            if let Some(occupant) = occupant.as_deref() {
                level.set_player_angle_degrees(occupant.angle_degrees());
                level.set_player_shadow(occupant.is_invisible());
            }
            level.step_actors(player);
            for effect in level.take_boss_death_effects() {
                self.start_boss_death(level, effect);
            }
            for line in level.take_monster_line_uses() {
                self.open_door_for_monster(level, line);
            }
            for crossing in level.take_monster_line_crossings() {
                self.cross_line_by(level, crossing, LineActivator::Monster);
            }
            for line in level.take_monster_shot_lines() {
                self.shoot_line(level, line, LineActivator::Monster);
            }
            for hit in level.take_player_hits() {
                let Some(occupant) = occupant.as_deref_mut() else { continue };
                if occupant.is_alive() {
                    let body = SightBody {
                        position: occupant.position(),
                        feet_z: occupant.feet_z(),
                        height: occupant.standing_height(),
                    };
                    let push =
                        level.player_thrust(hit, body, occupant.health());
                    occupant.thrust(push);
                    if let Some(rise) = hit.rise {
                        occupant.launch(rise);
                    }
                }
                occupant.take_damage(hit.damage, Some(hit.attacker));
            }
            self.doors.retain(|&sector, door| {
                door.step(level, sector, occupant.as_deref(), rate)
                    == DoorStatus::Active
            });
            self.ceilings.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
            });
            self.floors.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
                    != floor::PlaneStepResult::Arrived
            });
            self.platforms.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
            });
            let moved: Vec<_> = level
                .sectors()
                .enumerate()
                .filter(|&(index, sector)| {
                    self.previous_planes.get(index)
                        != Some(&[sector.floor_height, sector.ceiling_height])
                })
                .filter_map(|(index, _)| level.sector_id(index))
                .collect();
            level.crush_corpses(&moved);
            self.lights.step(level, rate);
            self.switches.step();
            self.steps = self.steps.saturating_add(1);
        }
    }

    /// Steps the occupant's weapon, alerts monsters that hear it start an
    /// attack and fires the attack; lines the shot hits run their gun
    /// activation.
    fn fire_weapon<O: MoverOccupant>(
        &mut self,
        level: &mut RuntimeLevel,
        occupant: &mut O,
    ) {
        let level_tics = level.level_tics();
        let attack = occupant.step_weapon(level_tics, level.random_mut());
        if occupant.take_weapon_noise() {
            level.noise_alert(occupant.position());
        }
        let shooter = SightBody {
            position: occupant.position(),
            feet_z: occupant.feet_z(),
            height: occupant.standing_height(),
        };
        let angle = occupant.angle_degrees();
        let aim = (angle, occupant.aim_slope());
        match attack {
            Some(WeaponAttack::GunShots { count, accurate }) => {
                level.fire_player_bullets(shooter, aim, count, accurate);
            }
            Some(WeaponAttack::SuperShotgunBlast) => {
                level.fire_super_shotgun(shooter, aim);
            }
            Some(WeaponAttack::Punch { berserk }) => {
                if let Some(facing) =
                    level.player_punch(shooter, angle, berserk)
                {
                    occupant.set_angle_degrees(facing);
                }
            }
            Some(WeaponAttack::Saw) => {
                if let Some(facing) = level.player_saw(shooter, angle) {
                    occupant.set_angle_degrees(facing);
                    occupant.lunge();
                }
            }
            Some(WeaponAttack::Missile { class }) => {
                level.fire_player_missile(shooter, aim, class);
            }
            None => {}
        }
        for line in level.take_shot_lines() {
            self.shoot_line(level, line, LineActivator::Player);
        }
    }

    /// Fraction of the next fixed step already elapsed, for drawing between
    /// the last two steps.
    #[must_use]
    pub fn interpolation_alpha(&self) -> f64 {
        self.clock.alpha()
    }

    /// Writes `[floor, ceiling]` render heights for every sector, in sector
    /// order, interpolated between the last two fixed steps.
    pub fn interpolated_plane_heights(
        &self,
        level: &RuntimeLevel,
        out: &mut Vec<f32>,
    ) {
        let alpha = self.clock.alpha();
        out.clear();
        for (index, sector) in level.sectors().enumerate() {
            let previous = self
                .previous_planes
                .get(index)
                .copied()
                .unwrap_or([sector.floor_height, sector.ceiling_height]);
            for (from, to) in previous
                .into_iter()
                .zip([sector.floor_height, sector.ceiling_height])
            {
                out.push((from + (to - from) * alpha) as f32);
            }
        }
    }
}

#[cfg(test)]
mod tests;
