//! Sector movers: doors, floors, ceilings, stairs, platforms and elevators.
//! [`activation`](crate::activation) starts them.
//!
//! Movers and lights advance with the world tic, in fixed steps at a
//! configurable [`SimulationRate`].
//! Presentation reads plane heights interpolated between the last two steps,
//! so motion is smooth at any frame rate without making rendering part of the
//! simulation.

mod boss_death;
mod ceiling;
mod door;
mod elevator;
mod floor;
mod new_surface;
mod occupants;
mod outcome;
mod platform;
mod step;
mod surfaces;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::clock::{FixedStepClock, SimulationRate};
use crate::level::{
    RestoreError, RuntimeLevel, RuntimeLine, RuntimeSector, RuntimeSectorId,
};
use crate::lights::SectorLights;
use crate::pushers::Pushers;
use crate::scroll::{ScrolledSurface, Scrollers};
use crate::specials::{Activation, ExitKind, KeyLock, LightAction};
use crate::switches::Switches;
use door::{Door, timed_doors};
use floor::FloorMover;

pub use door::DoorPhase;
pub(crate) use new_surface::change_floors;
pub use outcome::{MusicChange, UseOutcome};
pub use platform::PlatformPhase;
pub use surfaces::{
    changing_ceiling_surfaces, changing_floor_surfaces, movable_sectors,
    scrolling_surfaces,
};

/// Active sector movers for one level.
///
/// A [`World`](crate::World) owns the movers of its level and advances them:
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{PlayerCommand, RuntimeSectorId, SectorMovers, SimulationRate, UseOutcome};
///
/// let mut world = room::world()?;
/// let UseOutcome::DoorStarted { line, sector } = world.use_line_from_front(2) else {
///     return Err("no door".into());
/// };
/// for _ in 0..35 {
///     world.tick(PlayerCommand::default(), false);
/// }
/// let movers = world.movers();
/// assert_eq!(movers.active_count(), 1);
/// assert!(movers.door_phase(sector).is_some());
/// assert!(movers.platform_phase(sector).is_none());
/// assert!(!movers.switch_toggled(line)); // The door has no switch.
/// assert_eq!(movers.scroll_offsets().count(), 0); // Nothing scrolls here.
///
/// assert_eq!(movers.rate(), SimulationRate::DEFAULT);
/// assert_eq!((movers.rate().hz(), movers.level_tics()), (35.0, 35));
/// assert!((movers.level_seconds() - 1.0).abs() < 1e-9);
/// assert!((movers.rate().step_seconds() * 35.0 - 1.0).abs() < 1e-9);
///
/// // Heights to draw: the floor and ceiling of each sector.
/// let mut heights = Vec::new();
/// movers.interpolated_plane_heights(world.level(), &mut heights);
/// assert_eq!(heights.len(), 4);
/// println!("{} of the way to the next tic", movers.interpolation_alpha());
///
/// // The first tic of a level that is only drawn, never played.
/// let mut still = room::level()?;
/// let movers = SectorMovers::new(&mut still, SimulationRate::DEFAULT);
/// let flickering: Vec<(RuntimeSectorId, i32)> = movers.steady_lights().collect();
/// assert!(flickering.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SectorMovers {
    /// Not saved: a restored level starts at the beginning of a tic.
    #[serde(skip)]
    clock: FixedStepClock,
    doors: BTreeMap<RuntimeSectorId, Door>,
    ceilings: BTreeMap<RuntimeSectorId, ceiling::CeilingMover>,
    floors: BTreeMap<RuntimeSectorId, FloorMover>,
    stair_chains: Vec<floor::StairChain>,
    platforms: BTreeMap<RuntimeSectorId, platform::PlatformMover>,
    elevators: BTreeMap<RuntimeSectorId, elevator::ElevatorMover>,
    lights: SectorLights,
    scrollers: Scrollers,
    pushers: Pushers,
    switches: Switches,
    /// Not saved: every tic takes it.
    #[serde(skip)]
    exit: Option<ExitKind>,
    /// Whether `exit` takes away what the player carries. Not saved, as `exit`.
    #[serde(skip)]
    exit_resets: bool,
    /// The lock the player last met without its key. Not saved: every tic
    /// takes it.
    #[serde(skip)]
    refused_lock: Option<KeyLock>,
    /// The songs lines asked for. Not saved: every tic takes them.
    #[serde(skip)]
    music_changes: Vec<MusicChange>,
    /// Fixed steps taken since the level started.
    steps: u64,
    /// `[floor, ceiling]` for every sector before the latest step.
    /// Not saved: until the next step, planes are drawn where they are.
    #[serde(skip)]
    previous_planes: Vec<[f64; 2]>,
}

impl SectorMovers {
    /// Starts the level's timed doors, lights, scrollers and pushers. Draws
    /// random numbers for the lights, so start each level's movers only once,
    /// after its things are placed. Source: `P_SpawnSpecials`. See the [example](Self).
    #[must_use]
    pub fn new(level: &mut RuntimeLevel, rate: SimulationRate) -> Self {
        Self {
            clock: FixedStepClock::new(rate),
            doors: timed_doors(level, rate),
            ceilings: BTreeMap::new(),
            floors: BTreeMap::new(),
            stair_chains: Vec::new(),
            platforms: BTreeMap::new(),
            elevators: BTreeMap::new(),
            lights: SectorLights::new(level, rate),
            scrollers: Scrollers::new(level),
            pushers: Pushers::new(level),
            switches: Switches::default(),
            exit: None,
            exit_resets: false,
            refused_lock: None,
            music_changes: Vec::new(),
            steps: 0,
            previous_planes: level.sectors().map(plane_heights).collect(),
        }
    }

    /// Checks that every sector and line these saved movers act on is in
    /// `level`.
    pub(crate) fn check_restored(
        &self,
        level: &RuntimeLevel,
    ) -> Result<(), RestoreError> {
        let moved = self.doors.keys().chain(self.ceilings.keys());
        let moved =
            moved.chain(self.floors.keys()).chain(self.platforms.keys());
        let steps = self.stair_chains.iter().flat_map(|chain| chain.sectors());
        let moved = moved.chain(steps).chain(self.elevators.keys());
        for sector in moved.copied().chain(self.lights.sectors()) {
            level.check_sector(sector)?;
        }
        for line in self.switches.lines() {
            level.check_line(line)?;
        }
        self.scrollers.check_restored(level)?;
        self.pushers.check_restored(level)
    }

    #[must_use]
    /// Fixed-step rate used to advance movers and report tic timing.
    /// See the [example](Self).
    pub const fn rate(&self) -> SimulationRate {
        self.clock.rate()
    }

    /// The sectors whose light flickers, with a steady light to draw them in
    /// instead. The effects themselves keep running. See the [example](Self).
    pub fn steady_lights(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, i32)> + '_ {
        self.lights.steady()
    }

    /// Simulated time since the level started, in whole fixed steps. Classic
    /// texture animation is timed by it. See the [example](Self).
    #[must_use]
    pub fn level_seconds(&self) -> f64 {
        self.steps as f64 * self.clock.rate().step_seconds()
    }

    /// Completed classic tics of level time at the configured step rate.
    /// See the [example](Self).
    #[must_use]
    pub fn level_tics(&self) -> u32 {
        (self.steps as f64 * 35.0 / self.rate().hz()).floor() as u32
    }

    /// Whether a press has exchanged the switch texture of `line`, a linedef
    /// index. Repeatable switches change back after one second.
    /// See the [example](Self).
    #[must_use]
    pub fn switch_toggled(&self, line: usize) -> bool {
        self.switches.is_toggled(line)
    }

    /// Exchanges the switch texture of `line`, for one second if
    /// `repeatable`.
    pub(crate) fn toggle_switch(&mut self, line: usize, repeatable: bool) {
        self.switches.press(line, repeatable, self.clock.rate());
    }

    /// Every surface that scrolls, with the texels to add to its horizontal
    /// and vertical texture coordinates, interpolated between the last two
    /// fixed steps. A surface that several lines scroll comes once for each,
    /// and its offsets add up. See the [example](Self).
    pub fn scroll_offsets(
        &self,
    ) -> impl Iterator<Item = (ScrolledSurface, [f64; 2])> + '_ {
        self.scrollers.offsets(self.clock.alpha())
    }

    /// Number of movers currently changing sector state.
    /// See the [example](Self).
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.doors.len()
            + self.ceilings.len()
            + self.floors.len()
            + self.platforms.len()
            + self.elevators.len()
    }

    /// Phase of the door moving `sector`, if one is active.
    /// See the [example](Self).
    #[must_use]
    pub fn door_phase(&self, sector: RuntimeSectorId) -> Option<DoorPhase> {
        self.doors.get(&sector).map(|door| door.phase)
    }

    /// Phase of the platform moving `sector`, including a stopped platform.
    /// See the [example](Self).
    #[must_use]
    pub fn platform_phase(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<PlatformPhase> {
        self.platforms.get(&sector).map(|platform| platform.phase)
    }

    /// Changes the light of the sectors tagged by `line`. A sector with a
    /// moving door or floor does not start strobing.
    pub(crate) fn apply_light(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: LightAction,
    ) {
        let rate = self.clock.rate();
        self.lights.apply(level, line, action, rate, |sector| {
            self.doors.contains_key(&sector)
                || self.floors.contains_key(&sector)
        });
    }

    /// Whether this sector's floor plane can accept another floor mover.
    pub(super) fn floor_slot_available(
        &self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
    ) -> bool {
        !self.floors.contains_key(&sector)
            && !self.platforms.contains_key(&sector)
            && !self.elevators.contains_key(&sector)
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
            || self.elevators.contains_key(&sector)
            || (level.profile().shares_sector_mover_slot()
                && (self.floors.contains_key(&sector)
                    || self.platforms.contains_key(&sector)))
    }

    /// Asks for the level to end. The first request of a tic stands.
    pub(crate) fn request_exit(&mut self, kind: ExitKind) {
        self.exit.get_or_insert(kind);
    }

    /// Asks for the level to end, and for the player to start the next one with
    /// nothing. The first request of a tic stands.
    pub(crate) fn request_reset_exit(&mut self, kind: ExitKind) {
        self.exit_resets |= self.exit.is_none();
        self.request_exit(kind);
    }

    /// Whether the exit requested takes away what the player carries.
    pub(crate) const fn exit_resets(&self) -> bool {
        self.exit_resets
    }

    /// Whether the level is about to end.
    pub(crate) const fn is_exit_requested(&self) -> bool {
        self.exit.is_some()
    }

    /// Consumes the first exit requested since the last call.
    pub(crate) fn take_exit_request(&mut self) -> Option<ExitKind> {
        self.exit_resets = false;
        self.exit.take()
    }

    /// Remembers the lock that turned the player away.
    pub(crate) const fn refuse_lock(&mut self, lock: KeyLock) {
        self.refused_lock = Some(lock);
    }

    /// Consumes the lock the player last met without its key.
    pub(crate) fn take_refused_lock(&mut self) -> Option<KeyLock> {
        self.refused_lock.take()
    }

    /// Remembers that a line asked for a song.
    pub(crate) fn request_music(&mut self, change: MusicChange) {
        self.music_changes.push(change);
    }

    /// Consumes the songs that lines asked for since the last call, in order.
    pub(crate) fn take_music_changes(&mut self) -> Vec<MusicChange> {
        std::mem::take(&mut self.music_changes)
    }

    /// Fraction of the next fixed step already elapsed, for drawing between the
    /// last two steps. See the [example](Self).
    #[must_use]
    pub fn interpolation_alpha(&self) -> f64 {
        self.clock.alpha()
    }

    /// Writes `[floor, ceiling]` render heights for every sector, in sector
    /// order, interpolated between the last two fixed steps.
    /// See the [example](Self).
    pub fn interpolated_plane_heights(
        &self,
        level: &RuntimeLevel,
        out: &mut Vec<f32>,
    ) {
        let alpha = self.clock.alpha();
        out.clear();
        for (index, sector) in level.sectors().enumerate() {
            let current = plane_heights(sector);
            let previous =
                self.previous_planes.get(index).copied().unwrap_or(current);
            for (from, to) in previous.into_iter().zip(current) {
                out.push((from + (to - from) * alpha) as f32);
            }
        }
    }
}

/// The sectors an action on `line` moves: the one behind a line that is
/// pushed, or else every one with the line's tag.
fn target_sectors(
    level: &RuntimeLevel,
    line: &RuntimeLine,
) -> Vec<RuntimeSectorId> {
    let pushed = line
        .special
        .trigger
        .is_some_and(|trigger| trigger.activation == Activation::Manual);
    if pushed {
        line.back.into_iter().collect()
    } else {
        level.tagged_sectors(line.tag).collect()
    }
}

fn stone_move_tic(level: &RuntimeLevel) -> bool {
    // QUIRK: moving stone sounds on every eighth level tic, not from the
    // move's start, as in T_MoveFloor, T_MoveCeiling and T_PlatRaise.
    // Actor processing has already advanced the level counter for this tic.
    level.level_tics().wrapping_sub(1).is_multiple_of(8)
}

/// A sector's `[floor, ceiling]`.
const fn plane_heights(sector: &RuntimeSector) -> [f64; 2] {
    [sector.floor_height, sector.ceiling_height]
}

#[cfg(test)]
pub(crate) mod tests;
