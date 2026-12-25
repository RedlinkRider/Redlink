//! The flat and sector special that a moving floor or ceiling takes from
//! another sector.

use super::target_sectors;
use crate::level::{RuntimeLevel, RuntimeSector, RuntimeSectorId};
use crate::specials::{
    SectorSpecial, SpecialChange, SurfaceChange, SurfaceModel,
};
use redlink_definitions::LumpName;
use serde::{Deserialize, Serialize};

/// One of the two planes of a sector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Plane {
    Floor,
    Ceiling,
}

impl Plane {
    const fn height(self, sector: &RuntimeSector) -> f64 {
        match self {
            Self::Floor => sector.floor_height,
            Self::Ceiling => sector.ceiling_height,
        }
    }

    const fn flat(self, sector: &RuntimeSector) -> Option<LumpName> {
        match self {
            Self::Floor => sector.floor_flat,
            Self::Ceiling => sector.ceiling_flat,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct NewSurface {
    pub(super) flat: Option<LumpName>,
    /// `None` leaves the sector's special alone.
    pub(super) special: Option<SectorSpecial>,
}

impl NewSurface {
    /// The surface `change` gives sector `id`, whose `moving` plane goes to
    /// the height of the `target` plane of a neighbor. `None` without a
    /// model, which leaves the surface alone. `front` is the sector in front
    /// of the activating line. Source: `P_FindModelFloorSector` and
    /// `P_FindModelCeilingSector`.
    pub(super) fn find(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        moving: Plane,
        (target, height): (Plane, f64),
        front: Option<RuntimeSectorId>,
        change: SurfaceChange,
    ) -> Option<Self> {
        let model = match change.model {
            SurfaceModel::LineFront => level.sector(front?)?,
            SurfaceModel::Neighbour => level
                .neighbours(id)
                .find(|other| target.height(other) == height)?,
        };
        let special = match change.special {
            SpecialChange::Keep => None,
            SpecialChange::Clear => Some(SectorSpecial::NONE),
            SpecialChange::Copy => Some(model.special),
        };
        Some(Self { flat: moving.flat(model), special })
    }

    /// Puts the surface on the `moving` plane of sector `id`.
    pub(super) fn apply(
        self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        moving: Plane,
    ) {
        let Some(sector) = level.sector_mut(id) else { return };
        match moving {
            Plane::Floor => sector.floor_flat = self.flat,
            Plane::Ceiling => sector.ceiling_flat = self.flat,
        }
        if let Some(special) = self.special {
            sector.special = special;
        }
    }
}

/// Gives each tagged floor the surface of `model` where it is, and returns how
/// many sectors `line` selects, changed or not. Source:
/// `EV_DoChange`.
pub(super) fn change_floors(
    level: &mut RuntimeLevel,
    line: usize,
    model: SurfaceModel,
) -> usize {
    let Some(line) = level.line(line) else { return 0 };
    let (sectors, front) = (target_sectors(level, line), line.front);
    let change =
        SurfaceChange { model, special: SpecialChange::Copy, at_start: true };
    let floor = Plane::Floor;
    for &id in &sectors {
        let surface = level.sector(id).and_then(|sector| {
            let target = (floor, sector.floor_height);
            NewSurface::find(level, id, floor, target, front, change)
        });
        if let Some(surface) = surface {
            surface.apply(level, id, floor);
        }
    }
    sectors.len()
}
