//! The sectors bodies reach into, looked up once for everything that asks.
//!
//! Floors that carry and wind that blows ask it of the same bodies, on some
//! maps thousands of times a tic.

use std::collections::BTreeMap;

use crate::level::{
    ActorId, PositionQueryInput, RuntimeLevel, RuntimeSectorId, query_geometry,
};

/// Where one body stands.
#[derive(Default)]
struct Footing {
    /// The sector it stands in and every one it reaches into over a line,
    /// with repeats. Source: `P_CreateSecNodeList`.
    sectors: Vec<RuntimeSectorId>,
    /// The highest floor among those it can stand on.
    floor_z: f64,
}

impl Footing {
    fn find(level: &RuntimeLevel, body: PositionQueryInput) -> Self {
        let Some((geometry, lines)) = query_geometry(level, body) else {
            return Self::default();
        };
        let sectors = lines
            .iter()
            .filter_map(|&line| level.line(line))
            .flat_map(|line| [line.front, line.back])
            .flatten()
            .chain([geometry.sector])
            .collect();
        Self { sectors, floor_z: geometry.floor_z }
    }
}

/// The sectors each body reaches into, by actor, and `None` for the player.
///
/// It lasts for one step that only changes momentums, as nothing moves before
/// the next tic.
#[derive(Default)]
pub(crate) struct SectorsReached {
    bodies: BTreeMap<Option<ActorId>, Footing>,
}

impl SectorsReached {
    /// The highest floor `body` can stand on, if it stands in `sector` or
    /// reaches into it over a line. Source: `touching_sectorlist`.
    pub(crate) fn floor_in(
        &mut self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
        actor: Option<ActorId>,
        body: PositionQueryInput,
    ) -> Option<f64> {
        let footing = self
            .bodies
            .entry(actor)
            .or_insert_with(|| Footing::find(level, body));
        footing.sectors.contains(&sector).then_some(footing.floor_z)
    }
}

impl RuntimeLevel {
    /// The sector `body` stands in and every one it reaches into over a
    /// line, with repeats.
    pub(crate) fn sectors_reached(
        &self,
        body: PositionQueryInput,
    ) -> Vec<RuntimeSectorId> {
        Footing::find(self, body).sectors
    }
}
