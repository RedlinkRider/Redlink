//! Sectors with deep water, which look different from above, inside and below.
//!
//! Boom's line 242 draws a sector with some of the heights, flats and lights of
//! its control sector, by where the eye is. Source: `R_FakeFlat`; only the
//! facts are used.
//!
//! The mesh stays the same for all three views. Each such sector gets a *seen
//! sector* after the map's own ones, which its walls and planes follow, and
//! only the rows of the live tables for it change.

use std::collections::{BTreeMap, BTreeSet};

use redlink_resources::{LumpName, MapSector, MapSidedef};

use super::{
    MapScene, PlaneKind, SKY_FLAT, ScenePlane, ScrollingSurface, TextureShift,
};

/// Where the eye is in the deep water of its own sector. Every sector with
/// deep water is drawn for it, as in the original.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WaterView {
    /// At or above the control sector's ceiling.
    Above,
    /// Between its floor and ceiling, or in a sector without deep water.
    #[default]
    Between,
    /// At or below its floor, under water.
    Below,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct WaterSector {
    sector: usize,
    control: usize,
}

/// The sectors with deep water, and where the live tables have their rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct DeepWater {
    /// Sectors in the map.
    map_sectors: usize,
    /// By sector.
    water: Vec<WaterSector>,
    /// The sector whose light each plane of the map borrows, if any.
    borrowed_lights: BTreeMap<ScenePlane, usize>,
    /// Flats of the map that show a sky, besides [`SKY_FLAT`].
    pub(super) sky_flats: BTreeSet<LumpName>,
}

impl DeepWater {
    /// `controls` names the control sector of each sector with deep water.
    pub(super) fn new(
        controls: &BTreeMap<usize, usize>,
        borrowed_lights: &BTreeMap<ScenePlane, usize>,
        map_sectors: usize,
    ) -> Self {
        let water = controls
            .iter()
            .map(|(&sector, &control)| WaterSector { sector, control })
            .filter(|water| water.sector.max(water.control) < map_sectors)
            .collect();
        let borrowed_lights = borrowed_lights.clone();
        let sky_flats = BTreeSet::new();
        Self { map_sectors, water, borrowed_lights, sky_flats }
    }

    pub(super) fn is_sky_flat(&self, flat: LumpName) -> bool {
        flat.as_str() == SKY_FLAT || self.sky_flats.contains(&flat)
    }

    /// The sector that stands for `sector` in the mesh.
    pub(super) fn seen(&self, sector: usize) -> usize {
        self.water
            .binary_search_by_key(&sector, |water| water.sector)
            .map_or(sector, |index| self.map_sectors + index)
    }

    fn water_of(&self, seen: usize) -> Option<(usize, WaterSector)> {
        let index = seen.checked_sub(self.map_sectors)?;
        Some((index, *self.water.get(index)?))
    }

    /// The map's sector that `seen` stands for.
    pub(super) fn of_map(&self, seen: usize) -> usize {
        self.water_of(seen).map_or(seen, |(_, water)| water.sector)
    }

    /// Every seen sector.
    pub(super) fn seen_sectors(&self) -> impl Iterator<Item = usize> + '_ {
        (self.map_sectors..).take(self.water.len())
    }

    /// Appends the seen sectors as they look from between the planes, and
    /// points the sides at them.
    pub(super) fn add_seen_sectors(
        &self,
        sectors: &mut Vec<MapSector>,
        sidedefs: &mut [MapSidedef],
    ) {
        for water in &self.water {
            let (Some(own), Some(control)) = (
                sectors.get(water.sector).copied(),
                sectors.get(water.control).copied(),
            ) else {
                continue;
            };
            sectors.push(MapSector {
                floor_height: control.floor_height,
                ceiling_height: control.ceiling_height,
                ..own
            });
        }
        for side in sidedefs {
            side.sector = self.seen(side.sector);
        }
    }

    /// The map's sector whose ceiling is the highest that `seen` shows in any
    /// view.
    pub(super) fn highest_ceiling(
        &self,
        seen: usize,
        sectors: &[MapSector],
    ) -> usize {
        let Some((_, water)) = self.water_of(seen) else { return seen };
        let ceiling =
            |index: usize| sectors.get(index).map(|it| it.ceiling_height);
        if ceiling(water.control) > ceiling(water.sector) {
            water.control
        } else {
            water.sector
        }
    }

    /// Planes that hide the two ceilings of a seen sector under the map's sky:
    /// first the sky, which is drawn higher up, then the ceiling that other
    /// views have instead. Each shows only while it is above its plane.
    pub(super) fn sky_gates(&self, seen: usize) -> Option<[ScenePlane; 2]> {
        let (index, _) = self.water_of(seen)?;
        let gates = self.map_sectors + self.water.len() + index;
        Some([ScenePlane::floor(gates), ScenePlane::ceiling(gates)])
    }

    /// Rows of the light table for the map's sectors and the seen ones, whose
    /// planes can each have another light.
    pub(super) fn light_rows(&self) -> usize {
        self.map_sectors + 3 * self.water.len()
    }

    /// The row of the light table for `plane`.
    pub(super) fn light_row(&self, plane: ScenePlane) -> usize {
        match self.water_of(plane.sector) {
            None => self.lender(plane),
            Some((index, _)) => {
                let rows = self.map_sectors + self.water.len();
                rows + ScenePlane { sector: index, ..plane }.height_index()
            }
        }
    }

    /// The sector in whose light a plane of the map is drawn.
    fn lender(&self, plane: ScenePlane) -> usize {
        self.borrowed_lights.get(&plane).copied().unwrap_or(plane.sector)
    }

    /// The sector whose light `plane` of the mesh borrows from between the
    /// planes of deep water, if any.
    pub(super) fn borrowed_light(&self, plane: ScenePlane) -> Option<usize> {
        let sector = self.of_map(plane.sector);
        self.borrowed_lights.get(&ScenePlane { sector, ..plane }).copied()
    }

    /// The map's plane whose flat, light and scrolling `plane` shows.
    fn shown(&self, plane: ScenePlane, view: WaterView) -> ScenePlane {
        let sector = match (self.water_of(plane.sector), view) {
            (None, _) => plane.sector,
            (Some((_, water)), WaterView::Between) => water.sector,
            (Some((_, water)), _) => water.control,
        };
        ScenePlane { sector, ..plane }
    }

    /// The flat of `plane`, where `flat` gives those of the map's planes.
    ///
    /// The surface has two sides: from below it is the control sector's
    /// ceiling flat, and from above its ceiling the floor flat. Where that is
    /// sky, the other flat shows, as in MBF.
    pub(super) fn flat(
        &self,
        plane: ScenePlane,
        view: WaterView,
        flat: impl Fn(ScenePlane) -> Option<LumpName>,
    ) -> Option<LumpName> {
        let shown = self.shown(plane, view);
        let is_surface = matches!(
            (view, plane.kind),
            (WaterView::Below, PlaneKind::Ceiling)
                | (WaterView::Above, PlaneKind::Floor)
        ) && shown.sector != plane.sector;
        let name = flat(shown);
        if is_surface && name.is_some_and(|name| self.is_sky_flat(name)) {
            let kind = match plane.kind {
                PlaneKind::Floor => PlaneKind::Ceiling,
                PlaneKind::Ceiling => PlaneKind::Floor,
            };
            return flat(ScenePlane { kind, ..shown });
        }
        name
    }

    /// The planes of seen sectors that scroll in some view.
    pub(super) fn scrolling<'a>(
        &'a self,
        scrolls: impl Fn(ScrollingSurface) -> bool + 'a,
    ) -> impl Iterator<Item = ScenePlane> + 'a {
        self.seen_sectors()
            .flat_map(|seen| {
                [ScenePlane::floor(seen), ScenePlane::ceiling(seen)]
            })
            .filter(move |&plane| {
                [WaterView::Between, WaterView::Below]
                    .map(|view| {
                        ScrollingSurface::Plane(self.shown(plane, view))
                    })
                    .into_iter()
                    .any(&scrolls)
            })
    }
}

impl MapScene {
    /// Where an eye at height `eye` is in the deep water of `sector`, from the
    /// `heights` of the map's planes. See the [example](Self).
    #[must_use]
    pub fn water_view(
        &self,
        sector: usize,
        eye: f32,
        heights: &[f32],
    ) -> WaterView {
        let height = |plane: ScenePlane| heights.get(plane.height_index());
        let Some((_, water)) =
            self.deep_water.water_of(self.deep_water.seen(sector))
        else {
            return WaterView::Between;
        };
        if height(ScenePlane::floor(water.control)).is_some_and(|&z| eye <= z) {
            WaterView::Below
        } else if height(ScenePlane::ceiling(water.control))
            .is_some_and(|&z| eye >= z)
        {
            WaterView::Above
        } else {
            WaterView::Between
        }
    }

    /// Appends what the mesh needs for deep water to the height of every plane
    /// and the light of every sector of the map. The renderer takes no shorter
    /// tables, so call this for each new frame and before the upload, too;
    /// without deep water it does nothing. See the [example](Self).
    pub fn add_deep_water(
        &self,
        view: WaterView,
        heights: &mut Vec<f32>,
        lights: &mut Vec<i32>,
    ) {
        let water = &self.deep_water;
        heights.truncate(water.map_sectors * 2);
        lights.truncate(water.map_sectors);
        let height = |heights: &[f32], plane: ScenePlane| {
            heights.get(plane.height_index()).copied().unwrap_or(0.0)
        };
        let light = |lights: &[i32], sector: usize| {
            lights.get(sector).copied().unwrap_or(0)
        };
        for &WaterSector { sector, control } in &water.water {
            let floor = |sector| height(heights, ScenePlane::floor(sector));
            let ceiling = |sector| height(heights, ScenePlane::ceiling(sector));
            let planes = match view {
                WaterView::Above => [ceiling(control), ceiling(sector)],
                WaterView::Between => [floor(control), ceiling(control)],
                WaterView::Below => [floor(sector), floor(control)],
            };
            heights.extend(planes);
        }
        for (seen, &top) in water.seen_sectors().zip(&self.water_sky_tops) {
            let ceiling = height(heights, ScenePlane::ceiling(seen));
            let sky = top.map_or(ceiling, |top| {
                height(heights, ScenePlane::ceiling(top))
            });
            let open = ceiling.min(sky) - 1.0;
            heights.extend(match view {
                WaterView::Between => [open, ceiling],
                WaterView::Above | WaterView::Below => [sky, open],
            });
        }
        let shown =
            |seen, kind| water.shown(ScenePlane { sector: seen, kind }, view);
        for seen in water.seen_sectors() {
            lights.push(light(lights, shown(seen, PlaneKind::Floor).sector));
        }
        for seen in water.seen_sectors() {
            for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
                lights.push(light(lights, water.lender(shown(seen, kind))));
            }
        }
        if self.sector_colormaps {
            lights.resize(water.light_rows() + water.map_sectors, 0);
        }
    }

    /// Writes the first row of each sector's colormap in the colormap table
    /// after the lights that [`Self::add_deep_water`] made, 0 for the view's
    /// own colormap. Does nothing if no line of the map colors sectors. See the
    /// [example](Self).
    pub fn set_sector_colormaps(
        &self,
        first_rows: impl Iterator<Item = u32>,
        lights: &mut [i32],
    ) {
        if !self.sector_colormaps {
            return;
        }
        let rows = lights.iter_mut().skip(self.deep_water.light_rows());
        for (row, first) in rows.zip(first_rows) {
            *row = i32::try_from(first).unwrap_or(0);
        }
    }

    /// Gives the planes of seen sectors the scrolling of those they show.
    pub(super) fn scroll_deep_water(
        &self,
        view: WaterView,
        scrolls: &mut [TextureShift],
    ) {
        for (surface, &entry) in &self.scroll_entries {
            let &ScrollingSurface::Plane(plane) = surface else { continue };
            if self.deep_water.water_of(plane.sector).is_none() {
                continue;
            }
            let shown =
                ScrollingSurface::Plane(self.deep_water.shown(plane, view));
            let source = self
                .scroll_entries
                .get(&shown)
                .and_then(|&entry| scrolls.get(entry as usize).copied());
            if let Some(scroll) = scrolls.get_mut(entry as usize) {
                *scroll = source.unwrap_or_default();
            }
        }
    }
}
