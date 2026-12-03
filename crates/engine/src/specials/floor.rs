//! Fixed-step floor movers for tagged sectors.

use super::{FloorAction, SectorMovers, SimulationRate};
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::player::{PLAYER_HEIGHT, PlayerBody, check_position};

/// Classic floors move one map unit per tic.
const FLOOR_SPEED: f64 = 35.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct FloorMover {
    destination: f64,
}

impl SectorMovers {
    pub(super) fn start_tagged_floors(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: FloorAction,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let mut count = 0;
        for sector in level.tagged_sectors(line.tag) {
            if self.floors.contains_key(&sector)
                || (level.profile().shares_sector_mover_slot()
                    && self.doors.contains_key(&sector))
            {
                continue;
            }
            let Some(state) = level.sector(sector) else { continue };
            let FloorAction::RaiseBy { units } = action;
            let destination = state.floor_height + f64::from(units);
            self.floors.insert(sector, FloorMover { destination });
            count += 1;
        }
        count
    }
}

impl FloorMover {
    /// Returns whether the floor still owns the sector after this step.
    pub(super) fn step(
        self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        body: Option<&mut PlayerBody>,
        rate: SimulationRate,
    ) -> bool {
        let Some(sector) = level.sector(id) else { return false };
        let previous = sector.floor_height;
        let proposed = previous + FLOOR_SPEED * rate.step_seconds();
        let past_destination = proposed > self.destination;
        let next = proposed.min(self.destination);
        // Consider the effective opening at the body, which can straddle
        // multiple sectors at a portal.
        let before = body
            .as_ref()
            .and_then(|body| check_position(level, body.position()));
        if let Some(sector) = level.sector_mut(id) {
            sector.floor_height = next;
        }
        if let (Some(body), Some(before)) = (body, before)
            && let Some(after) = check_position(level, body.position())
            && after.floor_z != before.floor_z
        {
            if after.ceiling_z - after.floor_z < PLAYER_HEIGHT {
                if let Some(sector) = level.sector_mut(id) {
                    sector.floor_height = previous;
                }
            } else {
                body.follow_floor(before.floor_z, after);
            }
        }
        // Classic final snaps end the move even if clearance rejected the snap.
        !past_destination
    }
}
