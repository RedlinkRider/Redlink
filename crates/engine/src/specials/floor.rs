//! Fixed-step floor movers for tagged sectors.

use super::{FloorAction, SectorMovers, SectorSpecial, SimulationRate};
use crate::level::{RuntimeLevel, RuntimeSector, RuntimeSectorId};
use crate::player::{PLAYER_HEIGHT, PlayerBody, check_position};
use redlink_resources::LumpName;

/// Classic floors move one map unit per tic.
pub(super) const FLOOR_SPEED: f64 = 35.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct FloorMover {
    destination: f64,
    speed: f64,
    rising: bool,
    on_arrival: Option<FloorSurface>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaneStepResult {
    Blocked,
    Moving,
    Arrived,
}

#[derive(Clone, Copy, Debug)]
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
        let mut count = 0;
        let front = line
            .front
            .and_then(|id| level.sector(id))
            .map(FloorSurface::from_sector);
        let sectors: Vec<_> = level.tagged_sectors(line.tag).collect();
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

impl FloorMover {
    pub(super) const fn plane(
        destination: f64,
        speed: f64,
        rising: bool,
    ) -> Self {
        Self { destination, speed, rising, on_arrival: None }
    }

    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        action: FloorAction,
    ) -> Option<Self> {
        let sector = level.sector(id)?;
        let current = sector.floor_height;
        let neighbours = || {
            level.lines().filter_map(|line| match (line.front, line.back) {
                (Some(front), Some(back)) if front == id => level.sector(back),
                (Some(front), Some(back)) if back == id => level.sector(front),
                _ => None,
            })
        };
        let (destination, rising, turbo) = match action {
            FloorAction::RaiseBy { units }
            | FloorAction::RaiseByAndCopyFront { units } => {
                (current + f64::from(units), true, false)
            }
            FloorAction::RaiseByLowerTexture => {
                (current + f64::from(sector.lower_texture_height?), true, false)
            }
            FloorAction::RaiseToCeiling => {
                let destination = neighbours()
                    .map(|other| other.ceiling_height)
                    .fold(sector.ceiling_height, f64::min);
                (destination, true, false)
            }
            FloorAction::RaiseToNextFloor { turbo } => {
                let destination = neighbours()
                    .map(|other| other.floor_height)
                    .filter(|&floor| floor > current)
                    .reduce(f64::min)
                    .unwrap_or(current);
                (destination, true, turbo)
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
        })
    }

    pub(super) fn step(
        self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        body: Option<&mut PlayerBody>,
        rate: SimulationRate,
    ) -> PlaneStepResult {
        let Some(sector) = level.sector(id) else {
            return PlaneStepResult::Arrived;
        };
        let previous = sector.floor_height;
        let distance = self.speed * rate.step_seconds();
        let (next, past_destination) = if self.rising {
            let proposed = previous + distance;
            (proposed.min(self.destination), proposed > self.destination)
        } else {
            let proposed = previous - distance;
            (proposed.max(self.destination), proposed < self.destination)
        };
        let before = body
            .as_ref()
            .and_then(|body| check_position(level, body.position()));
        if let Some(sector) = level.sector_mut(id) {
            sector.floor_height = next;
        }
        let mut blocked = false;
        if let (Some(body), Some(before)) = (body, before)
            && let Some(after) = check_position(level, body.position())
            && after.floor_z != before.floor_z
        {
            if after.ceiling_z - after.floor_z < PLAYER_HEIGHT {
                blocked = true;
                if let Some(sector) = level.sector_mut(id) {
                    sector.floor_height = previous;
                }
            } else {
                body.follow_floor(before.floor_z, after);
            }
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
}
