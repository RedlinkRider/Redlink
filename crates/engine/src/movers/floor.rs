//! Fixed-step floor movers for tagged sectors.

use std::collections::BTreeSet;

use super::ceiling::CRUSHER_CLEARANCE;
use super::occupants::{
    MoverOccupant, actors_fit_sector, actors_on_floor, carry_actors,
    crusher_damage_due, damage_crushed_occupants, has_crushed_occupants,
};
use super::{SectorMovers, target_sectors};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSector, RuntimeSectorId};
use crate::specials::{
    FloorAction, FloorTarget, PlaneDirection, SectorSpecial, SpecialChange,
    StairAction, SurfaceChange, SurfaceModel,
};
use redlink_definitions::LumpName;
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
    on_arrival: Option<FloorSurface>,
    crushing: bool,
    damage_tic_remainder: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaneStepResult {
    Blocked,
    Moving,
    Arrived,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct FloorSurface {
    flat: Option<LumpName>,
    /// `None` leaves the sector's special alone.
    special: Option<SectorSpecial>,
}

impl FloorSurface {
    /// What `change` takes from `model`.
    fn of_model(model: &RuntimeSector, change: SpecialChange) -> Self {
        let special = match change {
            SpecialChange::Keep => None,
            SpecialChange::Clear => Some(SectorSpecial::NONE),
            SpecialChange::Copy => Some(model.special),
        };
        Self { flat: model.floor_flat, special }
    }

    fn apply(self, sector: &mut RuntimeSector) {
        sector.floor_flat = self.flat;
        if let Some(special) = self.special {
            sector.special = special;
        }
    }
}

impl SectorMovers {
    pub(super) fn start_tagged_floors(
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
                let surface = new_surface(
                    level,
                    id,
                    (action.target, destination),
                    front,
                    change,
                );
                if !change.at_start {
                    mover.on_arrival = surface;
                } else if let (Some(surface), Some(sector)) =
                    (surface, level.sector_mut(id))
                {
                    surface.apply(sector);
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

/// The surface `change` gives sector `id`, whose floor moves to a target at a
/// height; `None` without a model, which leaves the surface alone. A neighbor
/// is a model by its ceiling when the target is one. Source:
/// `P_FindModelFloorSector` and `P_FindModelCeilingSector`.
fn new_surface(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    (target, height): (FloorTarget, f64),
    front: Option<RuntimeSectorId>,
    change: SurfaceChange,
) -> Option<FloorSurface> {
    let model = match change.model {
        SurfaceModel::LineFront => level.sector(front?)?,
        SurfaceModel::Neighbour => level.neighbours(id).find(|other| {
            let other = match target {
                FloorTarget::LowestCeiling | FloorTarget::Ceiling => {
                    other.ceiling_height
                }
                _ => other.floor_height,
            };
            other == height
        })?,
    };
    Some(FloorSurface::of_model(model, change.special))
}

/// Two-sided links oriented from the front sector to the back sector.
fn oriented_neighbours(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> impl Iterator<Item = RuntimeSectorId> + '_ {
    level.lines().filter_map(move |line| {
        if line.has_two_sided_flag() && line.front == Some(sector) {
            line.back
        } else {
            None
        }
    })
}

/// Include every branch that could become usable after a floor transfer.
pub(super) fn collect_stair_sectors(
    level: &RuntimeLevel,
    tag: i32,
    changing: &BTreeSet<usize>,
    moving: &mut BTreeSet<usize>,
) {
    for seed in level.tagged_sectors(tag) {
        let Some(sector) = level.sector(seed) else { continue };
        let flat = sector.floor_flat;
        let changing_seed = changing.contains(&seed.index());
        let mut pending = vec![seed];
        let mut visited = BTreeSet::new();
        while let Some(current) = pending.pop() {
            if !visited.insert(current) {
                continue;
            }
            moving.insert(current.index());
            pending.extend(oriented_neighbours(level, current).filter(|&id| {
                changing_seed
                    || changing.contains(&id.index())
                    || level
                        .sector(id)
                        .is_some_and(|sector| sector.floor_flat == flat)
            }));
        }
    }
}

impl SectorMovers {
    pub(super) fn start_stairs(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: StairAction,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let (step, speed) = match action {
            StairAction::Slow8 => (8., FLOOR_SPEED / 4.),
            StairAction::Turbo16 => (16., FLOOR_SPEED * 4.),
        };
        let tag = line.tag;
        let mut last = None;
        let mut count = 0;
        while let Some(seed) = level
            .tagged_sectors(tag)
            .find(|&id| last.is_none_or(|last| id > last))
        {
            last = Some(seed);
            if !self.floor_slot_available(level, seed) {
                continue;
            }
            let Some(sector) = level.sector(seed) else { continue };
            let flat = sector.floor_flat;
            let mut height = sector.floor_height + step;
            let mut current = seed;
            loop {
                self.floors
                    .insert(current, FloorMover::plane(height, speed, true));
                count += 1;
                last = Some(current);
                let next = oriented_neighbours(level, current).find(|&id| {
                    if !level
                        .sector(id)
                        .is_some_and(|sector| sector.floor_flat == flat)
                    {
                        return false;
                    }
                    // Classic stairs count a matching link before testing ownership.
                    height += step;
                    self.floor_slot_available(level, id)
                });
                let Some(next) = next else { break };
                current = next;
            }
        }
        count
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
    let model = oriented_neighbours(level, ring)
        .find(|&sector| sector != hole && sector != ring)?;
    Some((ring, model))
}

impl SectorMovers {
    pub(super) fn start_donuts(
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
            raise.on_arrival = Some(FloorSurface {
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
        if past_destination
            && let (Some(surface), Some(sector)) =
                (self.on_arrival, level.sector_mut(id))
        {
            surface.apply(sector);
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
        if self.rising {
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
fn next_lower_floor(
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
