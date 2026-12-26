//! Finds the planes that go on past steps without a texture.
//!
//! The original leaves such a step open: below its floor, or above its
//! ceiling, the plane of the sector behind shows up to the step's foot.
//! Nothing shows above a sky.
//!
//! Only the outside border of a level area counts. A hole in the area
//! must not spread a pit floor under the surrounding room.

use std::collections::{BTreeMap, BTreeSet};

use redlink_resources::{MapLinedef, MapSector, MapSidedef, MapVertex};

use super::ceiling_openings::CeilingOpenings;
use super::free_standing::ShownPlanes;
use super::level_areas::{Outline, borders};
use super::{PlaneKind, SKY_FLAT};

struct Opening {
    barrier: usize,
    shown: ShownPlanes,
    edge: Option<[MapVertex; 2]>,
}

pub(super) struct OpenSteps {
    barriers: Vec<Outline>,
    /// For each sector, the barriers it is part of and what shows past it.
    past: BTreeMap<usize, Vec<Opening>>,
}

impl OpenSteps {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        sectors: &[MapSector],
        vertices: &[MapVertex],
        moving: &BTreeSet<usize>,
        ceiling_openings: &CeilingOpenings,
    ) -> Self {
        let open = |step: &MapSidedef, near: &MapSidedef, kind| {
            let (Some(inner), Some(outer)) =
                (sectors.get(step.sector), sectors.get(near.sector))
            else {
                return false;
            };
            let moves = moving.contains(&step.sector);
            match kind {
                PlaneKind::Floor => {
                    near.lower.is_none()
                        && (moves || inner.floor_height > outer.floor_height)
                }
                PlaneKind::Ceiling => {
                    near.upper.is_none()
                        && (moves
                            || inner.ceiling_height < outer.ceiling_height)
                        && inner
                            .ceiling_flat
                            .is_none_or(|flat| flat.as_str() != SKY_FLAT)
                }
            }
        };
        let mut barriers = Vec::new();
        let mut past: BTreeMap<usize, Vec<Opening>> = BTreeMap::new();
        for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
            for border in borders(lines, sides, sectors, vertices, moving, kind)
            {
                let Some(outline) = border.outline() else {
                    continue;
                };
                let mut openings = Vec::new();
                for edge in &border.0 {
                    if kind == PlaneKind::Ceiling
                        && ceiling_openings.border(edge.linedef)
                    {
                        continue;
                    }
                    let Some(near) =
                        edge.far.filter(|near| open(edge.near, near, kind))
                    else {
                        continue;
                    };
                    let step = edge.near.sector;
                    let shown = ShownPlanes {
                        sector: near.sector,
                        floor: kind == PlaneKind::Floor,
                        ceiling: kind == PlaneKind::Ceiling,
                        step: Some(step),
                    };
                    openings.push((step, shown, [edge.start, edge.end]));
                }
                // A single surrounding plane needs no clipping. Where
                // several meet, retain the edge each one starts at.
                let mut sources = BTreeMap::<usize, BTreeSet<_>>::new();
                for &(step, shown, _) in &openings {
                    if let Some(sector) = sectors.get(shown.sector) {
                        let source = match kind {
                            PlaneKind::Floor => {
                                (sector.floor_height, sector.floor_flat)
                            }
                            PlaneKind::Ceiling => {
                                (sector.ceiling_height, sector.ceiling_flat)
                            }
                        };
                        sources.entry(step).or_default().insert(source);
                    }
                }
                let mut seen = BTreeSet::new();
                for (step, shown, edge) in openings {
                    let multiple =
                        sources.get(&step).is_some_and(|s| s.len() > 1);
                    if multiple || seen.insert((step, shown.sector)) {
                        past.entry(step).or_default().push(Opening {
                            barrier: barriers.len(),
                            shown,
                            edge: multiple.then_some(edge),
                        });
                    }
                }
                barriers.push(outline);
            }
        }
        Self { barriers, past }
    }

    /// What shows at `point` below the floor of `step` and above its ceiling.
    pub(super) fn shown_past(
        &self,
        step: usize,
        point: MapVertex,
    ) -> impl Iterator<Item = (ShownPlanes, Option<[MapVertex; 2]>)> {
        let past = self.past.get(&step).into_iter().flatten();
        past.filter(move |opening| {
            self.barriers
                .get(opening.barrier)
                .is_some_and(|outline| outline.contains(point))
        })
        .map(|opening| (opening.shown, opening.edge))
    }
}

#[cfg(test)]
mod tests {
    use redlink_resources::LumpName;

    use super::*;

    fn sector(floor: i32, ceiling: i32, ceiling_flat: &str) -> MapSector {
        MapSector {
            floor_height: floor,
            ceiling_height: ceiling,
            floor_flat: None,
            ceiling_flat: LumpName::parse(ceiling_flat).ok(),
            light_level: 160,
            special: 0,
            tag: 0,
        }
    }

    /// Number of planes that show past a square of `inner` with sides of
    /// `size` standing in `outer`, and past `outer`.
    fn shown(size: f64, inner: MapSector, outer: MapSector) -> [usize; 2] {
        let square = |size: f64| {
            [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)]
                .map(|(x, y)| MapVertex { x: x * size, y: y * size })
        };
        let vertices = [square(size), square(size + 128.0)].concat();
        let line = |start: usize, front, back| MapLinedef {
            start,
            end: start / 4 * 4 + (start + 1) % 4,
            flags: 0,
            special: 0,
            tag: 0,
            front: Some(front),
            back,
        };
        let lines: Vec<_> = (0..4)
            .map(|start| line(start, 0, Some(1)))
            .chain((4..8).map(|start| line(start, 1, None)))
            .collect();
        let sides = [0, 1].map(|sector| MapSidedef {
            x_offset: 0,
            y_offset: 0,
            upper: None,
            lower: None,
            middle: None,
            sector,
        });
        let steps = OpenSteps::new(
            &lines,
            &sides,
            &[inner, outer],
            &vertices,
            &BTreeSet::new(),
            &CeilingOpenings::default(),
        );
        [(0, 0.0), (1, size / 2.0 + 8.0)].map(|(step, x)| {
            steps.shown_past(step, MapVertex { x, y: 0.0 }).count()
        })
    }

    #[test]
    fn planes_go_on_past_a_barrier() {
        let room = sector(0, 192, "CEILING");

        assert_eq!(shown(64.0, sector(128, 192, "CEILING"), room), [1, 0]);
        assert_eq!(shown(64.0, sector(0, 160, "CEILING"), room), [1, 0]);
        assert_eq!(shown(64.0, sector(0, 160, SKY_FLAT), room), [0, 0]);
    }

    #[test]
    fn planes_stay_out_from_under_rooms() {
        let room = sector(0, 192, "CEILING");

        assert_eq!(shown(64.0, sector(-128, 192, "CEILING"), room), [0, 0]);
        assert_eq!(shown(1024.0, sector(-128, 192, "CEILING"), room), [0, 0]);
        assert_eq!(shown(1024.0, sector(0, 320, "CEILING"), room), [0, 0]);
    }

    #[test]
    fn wide_barriers_show_the_planes_beyond_the_open_steps() {
        let room = sector(0, 192, "CEILING");
        for size in [255.0, 256.0, 257.0, 1024.0] {
            assert_eq!(shown(size, sector(128, 192, "CEILING"), room), [1, 0]);
            assert_eq!(shown(size, sector(0, 160, "CEILING"), room), [1, 0]);
            assert_eq!(shown(size, sector(0, 160, SKY_FLAT), room), [0, 0]);
        }
    }
}
