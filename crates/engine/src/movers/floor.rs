//! Fixed-step floor movers for tagged sectors.

use std::collections::BTreeSet;

use super::ceiling::CRUSHER_CLEARANCE;
use super::new_surface::{NewSurface, Plane};
use super::occupants::{
    MoverOccupant, actors_fit_sector, actors_on_floor, carry_actors,
    crusher_damage_due, damage_crushed_occupants, has_crushed_occupants,
};
use super::{SectorMovers, target_sectors};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeLine, RuntimeSectorId};
use crate::specials::{
    Activation, FloorAction, FloorTarget, PlaneDirection, SectorSpecial,
    StairAction, boom,
};
use serde::{Deserialize, Serialize};

pub(super) const FLOOR_SPEED: f64 = FloorAction::CLASSIC_SPEED;
/// How far above the highest neighbor a turbo floor stops. Source:
/// `turboLower`.
const TURBO_CLEARANCE: f64 = 8.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct FloorMover {
    destination: f64,
    speed: f64,
    rising: bool,
    on_arrival: Option<NewSurface>,
    crushing: bool,
    damage_tic_remainder: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaneStepResult {
    Blocked,
    Moving,
    Arrived,
}

impl SectorMovers {
    pub(crate) fn start_tagged_floors(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: FloorAction,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let (sectors, front) = (target_sectors(level, line), line.front);
        self.start_floors(level, sectors, front, action)
    }

    /// Starts `action` in every idle one of `sectors`. `front` is the sector
    /// in front of the activating line, if there is one, for actions that
    /// copy it.
    pub(super) fn start_floors(
        &mut self,
        level: &mut RuntimeLevel,
        sectors: Vec<RuntimeSectorId>,
        front: Option<RuntimeSectorId>,
        action: FloorAction,
    ) -> usize {
        let mut count = 0;
        for id in sectors {
            if !self.floor_slot_available(level, id) {
                continue;
            }
            let Some(destination) = floor_destination(level, id, action) else {
                continue;
            };
            let rising = action.direction == PlaneDirection::Up;
            let mut mover =
                FloorMover::plane(destination, action.speed, rising);
            mover.crushing = action.crushing;
            if let Some(change) = action.change {
                let target = match action.target {
                    FloorTarget::LowestCeiling | FloorTarget::Ceiling => {
                        Plane::Ceiling
                    }
                    _ => Plane::Floor,
                };
                let surface = NewSurface::find(
                    level,
                    id,
                    Plane::Floor,
                    (target, destination),
                    front,
                    change,
                );
                if !change.at_start {
                    mover.on_arrival = surface;
                } else if let Some(surface) = surface {
                    surface.apply(level, id, Plane::Floor);
                }
            }
            self.floors.insert(id, mover);
            count += 1;
        }
        count
    }
}

/// The height `action` moves the floor of sector `id` to. `None` when what it
/// is measured from is missing, which starts no move.
fn floor_destination(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    action: FloorAction,
) -> Option<f64> {
    let sector = level.sector(id)?;
    let current = sector.floor_height;
    let floors = || level.neighbours(id).map(|other| other.floor_height);
    let rising = action.direction == PlaneDirection::Up;
    let away = |units: u16| {
        let distance = f64::from(units);
        if rising { current + distance } else { current - distance }
    };
    let lowest_ceiling = || {
        level
            .neighbours(id)
            .map(|other| other.ceiling_height)
            .fold(sector.ceiling_height, f64::min)
    };
    Some(match action.target {
        FloorTarget::HighestFloor => floors().reduce(f64::max)?,
        FloorTarget::AboveHighestFloor => {
            let highest = floors().reduce(f64::max)?;
            if highest == current { highest } else { highest + TURBO_CLEARANCE }
        }
        FloorTarget::LowestFloor => floors().fold(current, f64::min),
        FloorTarget::NextFloor if rising => {
            next_higher_floor(level, id, current)
        }
        FloorTarget::NextFloor => next_lower_floor(level, id, current),
        FloorTarget::LowestCeiling => lowest_ceiling(),
        FloorTarget::BelowLowestCeiling => lowest_ceiling() - CRUSHER_CLEARANCE,
        FloorTarget::Ceiling => sector.ceiling_height,
        FloorTarget::LowerTexture => away(sector.lower_texture_height?),
        FloorTarget::By { units } => away(units),
    })
}

/// Links oriented from the front sector to the back sector, only across lines
/// with the two-sided flag if `flagged`.
fn oriented_neighbours(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    flagged: bool,
) -> impl Iterator<Item = RuntimeSectorId> + '_ {
    level
        .lines()
        .filter(move |line| {
            line.front == Some(sector)
                && (line.has_two_sided_flag() || !flagged)
        })
        .filter_map(|line| line.back)
}

/// The sectors stairs may step to from `sector`, whatever their flats.
fn next_steps(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    stairs: StairAction,
) -> impl Iterator<Item = RuntimeSectorId> + '_ {
    // Only Boom's own stairs need no flag, as in EV_DoGenStairs.
    oriented_neighbours(level, sector, !stairs.alternates)
}

/// Include every branch that could become usable after a floor transfer.
pub(super) fn collect_stair_sectors(
    level: &RuntimeLevel,
    line: &RuntimeLine,
    stairs: StairAction,
    changing: &BTreeSet<usize>,
    moving: &mut BTreeSet<usize>,
) {
    for seed in target_sectors(level, line) {
        let Some(sector) = level.sector(seed) else { continue };
        let flat = sector.floor_flat;
        let any_flat = stairs.any_flat || changing.contains(&seed.index());
        let mut pending = vec![seed];
        let mut visited = BTreeSet::new();
        while let Some(current) = pending.pop() {
            if !visited.insert(current) {
                continue;
            }
            moving.insert(current.index());
            pending.extend(next_steps(level, current, stairs).filter(|&id| {
                any_flat
                    || changing.contains(&id.index())
                    || level
                        .sector(id)
                        .is_some_and(|sector| sector.floor_flat == flat)
            }));
        }
    }
}

/// Stairs that cannot start again, not even at a finished step, before all of
/// them are done. Source: Boom's `stairlock`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct StairChain {
    steps: Vec<RuntimeSectorId>,
    /// The steps that still move.
    building: Vec<RuntimeSectorId>,
}

impl StairChain {
    pub(super) fn sectors(&self) -> &[RuntimeSectorId] {
        &self.steps
    }

    /// Forgets the steps that `moves` denies, and returns whether any is left.
    pub(super) fn still_builds(
        &mut self,
        moves: impl Fn(RuntimeSectorId) -> bool,
    ) -> bool {
        self.building.retain(|&step| moves(step));
        !self.building.is_empty()
    }
}

impl SectorMovers {
    pub(crate) fn start_stairs(
        &mut self,
        level: &mut RuntimeLevel,
        line_index: usize,
        action: StairAction,
    ) -> usize {
        let Some(line) = level.line(line_index) else { return 0 };
        let special = line.special;
        let seeds = target_sectors(level, line);
        let counts_busy = level.profile().counts_busy_stairs();
        let crushing =
            action.crushes_in_boom && level.profile().fast_stairs_crush();
        let rising = action.direction == PlaneDirection::Up;
        let step = if rising { action.step } else { -action.step };
        let mut last = None;
        let mut count = 0;
        while let Some(&seed) =
            seeds.iter().find(|&&id| last.is_none_or(|last| id > last))
        {
            last = Some(seed);
            if !self.step_available(level, seed, action) {
                continue;
            }
            let Some(sector) = level.sector(seed) else { continue };
            let flat = sector.floor_flat;
            let mut height = sector.floor_height + step;
            let mut steps = vec![seed];
            let mut current = seed;
            loop {
                let mover = FloorMover::plane(height, action.speed, rising);
                self.floors.insert(current, FloorMover { crushing, ..mover });
                // QUIRK: the search for more stairs goes on from the last step
                // built, as in EV_BuildStairs, and passes over tagged sectors
                // before it.
                if counts_busy {
                    last = Some(current);
                }
                let next = next_steps(level, current, action).find(|&id| {
                    if !action.any_flat
                        && level
                            .sector(id)
                            .is_none_or(|sector| sector.floor_flat != flat)
                    {
                        return false;
                    }
                    let available = self.step_available(level, id, action);
                    // QUIRK: a busy sector counts as a step though it is none,
                    // as in EV_BuildStairs.
                    if available || counts_busy {
                        height += step;
                    }
                    available
                });
                let Some(next) = next else { break };
                steps.push(next);
                current = next;
            }
            count += steps.len();
            if action.alternates {
                let building = steps.clone();
                self.stair_chains.push(StairChain { steps, building });
            }
        }
        // QUIRK: a pushed line always builds the same way, as in
        // EV_DoGenStairs, which returns early for it.
        let pushed = special
            .trigger
            .is_some_and(|trigger| trigger.activation == Activation::Manual);
        if count > 0 && action.alternates && !pushed {
            let next = boom::reversed_stairs(special.raw);
            level.set_line_special(line_index, next);
        }
        count
    }

    fn step_available(
        &self,
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        stairs: StairAction,
    ) -> bool {
        self.floor_slot_available(level, id)
            && !(stairs.alternates
                && self
                    .stair_chains
                    .iter()
                    .any(|chain| chain.sectors().contains(&id)))
    }
}

/// The ring is across the hole's first line. The model is across the
/// first outward-facing ring line that leads away from the hole.
pub(super) fn donut_sectors(
    level: &RuntimeLevel,
    hole: RuntimeSectorId,
) -> Option<(RuntimeSectorId, RuntimeSectorId)> {
    let edge = level
        .lines()
        .find(|line| line.front == Some(hole) || line.back == Some(hole))?;
    if !edge.has_two_sided_flag() {
        return None;
    }
    let ring = if edge.front == Some(hole) { edge.back? } else { edge.front? };
    if ring == hole {
        return None;
    }
    let model = oriented_neighbours(level, ring, true)
        .find(|&sector| sector != hole && sector != ring)?;
    Some((ring, model))
}

impl SectorMovers {
    pub(crate) fn start_donuts(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let mut count = 0;
        for hole in level.tagged_sectors(line.tag) {
            let Some((ring, model)) = donut_sectors(level, hole) else {
                continue;
            };
            if !self.floor_slot_available(level, hole)
                || !self.floor_slot_available(level, ring)
            {
                continue;
            }
            let Some(model) = level.sector(model) else { continue };
            let mut raise =
                FloorMover::plane(model.floor_height, FLOOR_SPEED / 2., true);
            raise.on_arrival = Some(NewSurface {
                flat: model.floor_flat,
                special: Some(SectorSpecial::NONE),
            });
            let lower =
                FloorMover::plane(model.floor_height, FLOOR_SPEED / 2., false);
            self.floors.insert(ring, raise);
            self.floors.insert(hole, lower);
            count += 2;
        }
        count
    }
}

impl FloorMover {
    pub(super) const fn plane(
        destination: f64,
        speed: f64,
        rising: bool,
    ) -> Self {
        Self {
            destination,
            speed,
            rising,
            on_arrival: None,
            crushing: false,
            damage_tic_remainder: 0.0,
        }
    }

    pub(super) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        mut occupant: Option<&mut impl MoverOccupant>,
        rate: SimulationRate,
    ) -> PlaneStepResult {
        let Some(sector) = level.sector(id) else {
            return PlaneStepResult::Arrived;
        };
        let previous = sector.floor_height;
        let ceiling = sector.ceiling_height;
        let holds = level.profile().planes_hold_at_obstacles();
        let destination = if holds && self.rising {
            self.destination.min(ceiling)
        } else {
            self.destination
        };
        let (next, past_destination) =
            self.next_height(previous, destination, rate);
        let refusable = if holds {
            self.rising || past_destination
        } else {
            !self.crushing
        };
        let heights = (previous, next);
        let blocked = self.move_floor(
            level,
            id,
            heights,
            refusable,
            occupant.as_deref_mut(),
        );
        // A crushing floor that is held damages what it would have squeezed.
        let held = blocked && self.crushing;
        if held {
            set_floor(level, id, next);
        }
        if self.crushing
            && has_crushed_occupants(level, id, occupant.as_deref())
            && crusher_damage_due(&mut self.damage_tic_remainder, rate)
        {
            damage_crushed_occupants(level, id, occupant);
        }
        if held {
            set_floor(level, id, previous);
        }
        if past_destination && let Some(surface) = self.on_arrival {
            surface.apply(level, id, Plane::Floor);
        }
        // A final snap ends the move even when clearance rejects the snap.
        if past_destination {
            PlaneStepResult::Arrived
        } else if blocked {
            PlaneStepResult::Blocked
        } else {
            PlaneStepResult::Moving
        }
    }

    /// The height one step on from `previous`, held at `destination`, and
    /// whether the step would pass it.
    fn next_height(
        &self,
        previous: f64,
        destination: f64,
        rate: SimulationRate,
    ) -> (f64, bool) {
        let distance = self.speed * rate.step_seconds();
        if self.rising {
            let proposed = previous + distance;
            (proposed.min(destination), proposed > destination)
        } else {
            let proposed = previous - distance;
            (proposed.max(destination), proposed < destination)
        }
    }

    /// Moves the floor from `previous` to `next` and carries what stands on
    /// it. Returns whether something without room blocked the move, which
    /// puts the floor back; only a `refusable` move is blocked.
    fn move_floor(
        &self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        (previous, next): (f64, f64),
        refusable: bool,
        occupant: Option<&mut impl MoverOccupant>,
    ) -> bool {
        let before =
            occupant.as_deref().and_then(|occupant| occupant.opening(level));
        let riders = actors_on_floor(level, id);
        set_floor(level, id, next);
        if next > previous {
            level.crush_corpses(id);
        }
        let mut blocked = refusable && !actors_fit_sector(level, id);
        if blocked {
            set_floor(level, id, previous);
        }
        if !blocked
            && let (Some(occupant), Some(before)) = (occupant, before)
            && let Some(after) = occupant.opening(level)
            && after.floor_z != before.floor_z
        {
            if occupant.is_alive()
                && after.ceiling_z - after.floor_z < occupant.standing_height()
                && refusable
            {
                blocked = true;
                set_floor(level, id, previous);
            } else {
                occupant.follow_floor(before.floor_z, after);
            }
        }
        if !blocked {
            carry_actors(level, id, &riders);
        }
        blocked
    }
}

fn set_floor(level: &mut RuntimeLevel, id: RuntimeSectorId, height: f64) {
    if let Some(sector) = level.sector_mut(id) {
        sector.floor_height = height;
    }
}

/// The lowest neighbouring floor above `current`, or `current` when there is
/// none. Source: `P_FindNextHighestFloor`.
pub(super) fn next_higher_floor(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    current: f64,
) -> f64 {
    level
        .neighbours(id)
        .map(|other| other.floor_height)
        .filter(|&floor| floor > current)
        .reduce(f64::min)
        .unwrap_or(current)
}

/// The highest neighbouring floor below `current`, or `current` when there is
/// none. Source: Boom's `P_FindNextLowestFloor`.
pub(super) fn next_lower_floor(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    current: f64,
) -> f64 {
    level
        .neighbours(id)
        .map(|other| other.floor_height)
        .filter(|&floor| floor < current)
        .reduce(f64::max)
        .unwrap_or(current)
}
