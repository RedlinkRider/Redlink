//! Finds openings in a ceiling that the original never shows.
//!
//! Around such an opening every step up to the higher ceiling lacks an upper
//! texture, so the original draws the ceiling behind the step across it. The
//! higher ceiling would only appear above the highest slope the original could
//! look up.

use std::collections::BTreeSet;

use redlink_resources::{MapLinedef, MapSector, MapSidedef, MapVertex};

use super::PlaneKind;
use super::level_areas::{Border, Outline, borders};
use crate::scene::shading::SKY_TOP_SLOPE;

#[derive(Default)]
pub(super) struct CeilingOpenings(Vec<Opening>);

struct Opening {
    outline: Outline,
    linedefs: BTreeSet<usize>,
    /// The sector whose ceiling goes on across the opening.
    around: usize,
    ceiling: i32,
}

impl CeilingOpenings {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        sectors: &[MapSector],
        vertices: &[MapVertex],
        moving: &BTreeSet<usize>,
    ) -> Self {
        // A moving floor inside an opening doesn't divide it.
        let level = BTreeSet::new();
        let kind = PlaneKind::Ceiling;
        Self(
            borders(lines, sides, sectors, vertices, &level, kind)
                .iter()
                .filter_map(|border| Opening::new(border, sectors, moving))
                .collect(),
        )
    }

    /// The sector whose ceiling hides one at `height` above `point`.
    pub(super) fn ceiling_across(
        &self,
        point: MapVertex,
        height: i32,
    ) -> Option<usize> {
        self.0
            .iter()
            .filter(|opening| {
                opening.ceiling < height && opening.outline.contains(point)
            })
            .min_by_key(|opening| opening.ceiling)
            .map(|opening| opening.around)
    }

    /// Whether `linedef` is at the edge of an opening.
    pub(super) fn border(&self, linedef: usize) -> bool {
        self.0.iter().any(|opening| opening.linedefs.contains(&linedef))
    }
}

impl Opening {
    fn new(
        border: &Border,
        sectors: &[MapSector],
        moving: &BTreeSet<usize>,
    ) -> Option<Self> {
        let mut above = i32::MAX;
        let mut highest = None;
        for edge in &border.0 {
            let (near, far) = (edge.near, edge.far?);
            let (inner, outer) =
                (sectors.get(near.sector)?, sectors.get(far.sector)?);
            let open = near.upper.is_none()
                && outer.ceiling_height < inner.ceiling_height
                && inner.floor_height < outer.ceiling_height
                && !moving.contains(&near.sector)
                && !moving.contains(&far.sector);
            if !open {
                return None;
            }
            above = above.min(inner.ceiling_height);
            highest = highest.max(Some((outer.ceiling_height, far.sector)));
        }
        let (ceiling, around) = highest?;
        let outline = border.outline()?;
        let rise = f64::from(above) - f64::from(ceiling);
        (rise >= outline.diameter() * f64::from(SKY_TOP_SLOPE)).then(|| Self {
            outline,
            linedefs: border.0.iter().map(|edge| edge.linedef).collect(),
            around,
            ceiling,
        })
    }
}

#[cfg(test)]
mod tests {
    use redlink_resources::LumpName;

    use super::super::SKY_FLAT;
    use super::*;

    /// The sector drawn over a 128-unit square whose ceiling has `flat` and
    /// `height`, in a room 100 high whose first step has the texture `upper`.
    fn over_square(
        height: i32,
        flat: &str,
        upper: Option<LumpName>,
    ) -> Option<usize> {
        let sector = |ceiling_height, flat| MapSector {
            floor_height: 0,
            ceiling_height,
            floor_flat: None,
            ceiling_flat: LumpName::parse(flat).ok(),
            light_level: 160,
            special: 0,
            tag: 0,
        };
        let side = |sector, upper| MapSidedef {
            x_offset: 0,
            y_offset: 0,
            upper,
            lower: None,
            middle: None,
            sector,
        };
        let line = |start, front| MapLinedef {
            start,
            end: (start + 1) % 4,
            flags: 0,
            special: 0,
            tag: 0,
            front: Some(front),
            back: Some(2),
        };
        let vertices = [(0.0, 0.0), (0.0, 128.0), (128.0, 128.0), (128.0, 0.0)]
            .map(|(x, y)| MapVertex { x, y });
        let openings = CeilingOpenings::new(
            &[line(0, 0), line(1, 1), line(2, 1), line(3, 1)],
            &[side(0, upper), side(0, None), side(1, None)],
            &[sector(height, flat), sector(100, "CEILING")],
            &vertices,
            &BTreeSet::new(),
        );
        assert_eq!(
            openings.ceiling_across(MapVertex { x: 200.0, y: 64.0 }, height),
            None
        );
        openings.ceiling_across(MapVertex { x: 64.0, y: 64.0 }, height)
    }

    #[test]
    fn a_ceiling_the_original_never_shows_is_covered() {
        assert_eq!(over_square(300, SKY_FLAT, None), Some(1));
        assert_eq!(over_square(300, "CEILING", None), Some(1));
    }

    #[test]
    fn a_visible_opening_stays() {
        let wall = LumpName::parse("WALL").ok();
        assert_eq!(over_square(116, SKY_FLAT, None), None);
        assert_eq!(over_square(116, "CEILING", None), None);
        assert_eq!(over_square(300, SKY_FLAT, wall), None);
    }
}
