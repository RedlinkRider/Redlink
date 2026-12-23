//! Fixed-step floor movers for tagged sectors.

use std::collections::BTreeSet;

use super::SectorMovers;
use super::ceiling::CRUSHER_CLEARANCE;
use super::occupants::{
    MoverOccupant, actors_fit_sector, actors_on_floor, carry_actors,
    crusher_damage_due, damage_crushed_occupants, has_crushed_occupants,
};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSector, RuntimeSectorId};
use crate::specials::{FloorAction, SectorSpecial, StairAction};
use redlink_definitions::LumpName;
use serde::{Deserialize, Serialize};

/// Classic floors move one map unit per tic.
pub(super) const FLOOR_SPEED: f64 = 35.0;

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
    special: SectorSpecial,
}

impl FloorSurface {
    fn from_sector(sector: &RuntimeSector) -> Self {
        Self { flat: sector.floor_flat, special: sector.special }
    }

    fn apply(self, sector: &mut RuntimeSector) {
        sector.floor_flat = self.flat;
        sector.special = self.special;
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
        let front = line
            .front
            .and_then(|id| level.sector(id))
            .map(FloorSurface::from_sector);
        self.start_floors(level, line.tag, front, action)
    }

    /// Starts `action` in every idle sector tagged `tag`, for specials
    /// without an activating line.
    pub(super) fn start_floors_by_tag(
        &mut self,
        level: &mut RuntimeLevel,
        tag: i32,
        action: FloorAction,
    ) -> usize {
        self.start_floors(level, tag, None, action)
    }

    /// Starts `action` in every idle sector tagged `tag`. `front` is the
    /// activating line's front sector surface, for actions that copy it.
    fn start_floors(
        &mut self,
        level: &mut RuntimeLevel,
        tag: i32,
        front: Option<FloorSurface>,
        action: FloorAction,
    ) -> usize {
        let mut count = 0;
        let sectors: Vec<_> = level.tagged_sectors(tag).collect();
        for sector in sectors {
            if !self.floor_slot_available(level, sector) {
                continue;
            }
            let Some(mover) = FloorMover::start(level, sector, action) else {
                continue;
            };
            if matches!(action, FloorAction::RaiseByAndCopyFront { .. })
                && let (Some(surface), Some(target)) =
                    (front, level.sector_mut(sector))
            {
                surface.apply(target);
            }
            self.floors.insert(sector, mover);
            count += 1;
        }
        count
    }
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
                special: SectorSpecial::NONE,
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

    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        action: FloorAction,
    ) -> Option<Self> {
        let sector = level.sector(id)?;
        let current = sector.floor_height;
        let neighbours = || level.neighbours(id);
        let (destination, rising, turbo) = match action {
            FloorAction::RaiseBy { units }
            | FloorAction::RaiseByAndCopyFront { units } => {
                (current + f64::from(units), true, false)
            }
            FloorAction::RaiseByLowerTexture => {
                (current + f64::from(sector.lower_texture_height?), true, false)
            }
            FloorAction::RaiseToCeiling
            | FloorAction::RaiseToLowestCeilingCrush => {
                let ceiling = neighbours()
                    .map(|other| other.ceiling_height)
                    .fold(sector.ceiling_height, f64::min);
                let clearance =
                    if action == FloorAction::RaiseToLowestCeilingCrush {
                        CRUSHER_CLEARANCE
                    } else {
                        0.0
                    };
                (ceiling - clearance, true, false)
            }
            FloorAction::RaiseToNextFloor { turbo } => {
                (next_higher_floor(level, id, current), true, turbo)
            }
            FloorAction::LowerToLowest
            | FloorAction::LowerToLowestAndCopyNeighbour => {
                let destination = neighbours()
                    .map(|other| other.floor_height)
                    .fold(current, f64::min);
                (destination, false, false)
            }
            FloorAction::LowerToHighest { turbo } => {
                // A missing neighbour provides no target height.
                let mut destination = neighbours()
                    .map(|other| other.floor_height)
                    .reduce(f64::max)?;
                if turbo && destination != current {
                    destination += 8.;
                }
                (destination, false, turbo)
            }
        };
        let on_arrival = if action == FloorAction::LowerToLowestAndCopyNeighbour
        {
            neighbours()
                .find(|other| other.floor_height == destination)
                .map(FloorSurface::from_sector)
        } else {
            None
        };
        Some(Self {
            destination,
            speed: if turbo { 4. * FLOOR_SPEED } else { FLOOR_SPEED },
            rising,
            on_arrival,
            crushing: action == FloorAction::RaiseToLowestCeilingCrush,
            damage_tic_remainder: 0.0,
        })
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
        let (next, past_destination) = self.next_height(previous, rate);
        let blocked =
            self.move_floor(level, id, previous, next, occupant.as_deref_mut());
        if self.crushing
            && has_crushed_occupants(level, id, occupant.as_deref())
            && crusher_damage_due(&mut self.damage_tic_remainder, rate)
        {
            damage_crushed_occupants(level, id, occupant);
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

    /// The height one step on from `previous`, held at the destination, and
    /// whether the step would pass it.
    fn next_height(&self, previous: f64, rate: SimulationRate) -> (f64, bool) {
        let distance = self.speed * rate.step_seconds();
        if self.rising {
            let proposed = previous + distance;
            (proposed.min(self.destination), proposed > self.destination)
        } else {
            let proposed = previous - distance;
            (proposed.max(self.destination), proposed < self.destination)
        }
    }

    /// Moves the floor from `previous` to `next` and carries what stands on
    /// it. Returns whether something without room blocked the move, which
    /// puts the floor back; a crushing floor is never blocked.
    fn move_floor(
        &self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        previous: f64,
        next: f64,
        occupant: Option<&mut impl MoverOccupant>,
    ) -> bool {
        let before =
            occupant.as_deref().and_then(|occupant| occupant.opening(level));
        let riders = actors_on_floor(level, id);
        if let Some(sector) = level.sector_mut(id) {
            sector.floor_height = next;
        }
        if self.rising {
            level.crush_corpses(id);
        }
        let mut blocked = !actors_fit_sector(level, id) && !self.crushing;
        if blocked && let Some(sector) = level.sector_mut(id) {
            sector.floor_height = previous;
        }
        if !blocked
            && let (Some(occupant), Some(before)) = (occupant, before)
            && let Some(after) = occupant.opening(level)
            && after.floor_z != before.floor_z
        {
            if occupant.is_alive()
                && after.ceiling_z - after.floor_z < occupant.standing_height()
                && !self.crushing
            {
                blocked = true;
                if let Some(sector) = level.sector_mut(id) {
                    sector.floor_height = previous;
                }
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
