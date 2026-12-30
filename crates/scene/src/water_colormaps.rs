//! The colormaps that a level's deep water gives the view.

use std::collections::BTreeMap;

use redlink_engine::{
    MapPoint, RuntimeLevel, RuntimeSectorId, colormap_sidedefs,
};
use redlink_render::mesh::WaterView;
use redlink_render::{CameraPose, ViewPalette};
use redlink_resources::{
    DecodedMap, LumpName, Palette, PaletteSet, ResourceError, ResourceStore,
};

/// Every colormap that the deep water of a level draws the view with, and
/// where. See the [crate example](crate).
#[derive(Clone, Debug, Default)]
pub struct WaterColormaps {
    /// Per sector with deep water: the colormaps for an eye above, inside and
    /// below it, as indices of `palettes`.
    of_sector: BTreeMap<RuntimeSectorId, [Option<usize>; 3]>,
    /// Per colormap: the palettes of the view.
    palettes: Vec<Vec<ViewPalette>>,
}

impl WaterColormaps {
    /// Decodes the colormaps that the control lines of `level` name in place
    /// of their upper, middle and lower textures. `map` is the level's map.
    /// Names of no colormap leave the view as it is.
    /// Source: `P_LoadSideDefs2`.
    ///
    /// # Errors
    ///
    /// Returns an error if the level names colormaps, but the game's
    /// `COLORMAP` is missing or malformed.
    pub fn decode(
        resources: &ResourceStore,
        map: &DecodedMap,
        level: &RuntimeLevel,
        palette: &Palette,
        palettes: &PaletteSet,
    ) -> Result<Self, ResourceError> {
        let named = colormap_sidedefs(level);
        if named.is_empty() {
            return Ok(Self::default());
        }
        let game = resources.decode_game_colormaps()?;
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let mut decoded = Vec::new();
        let mut indices = BTreeMap::new();
        let mut index = |name: LumpName| {
            *indices.entry(name).or_insert_with(|| {
                let colormap =
                    resources.named_colormap(name, palette, &game)?;
                decoded.push(ViewPalette::all(palettes, &colormap));
                Some(decoded.len() - 1)
            })
        };
        let mut of_sector = BTreeMap::new();
        for (sector, control) in level.deep_water() {
            let side = named.get(&control).and_then(|side| sidedefs.get(*side));
            if let Some(side) = side {
                let names = [side.upper, side.middle, side.lower];
                of_sector.insert(
                    sector,
                    names.map(|name| name.and_then(&mut index)),
                );
            }
        }
        Ok(Self { of_sector, palettes: decoded })
    }

    /// The colormap for a view from `camera`, which sees the water of its
    /// sector as `view`. `None` stands for the game's own.
    /// Source: `R_SetupFrame`.
    #[must_use]
    pub fn at(
        &self,
        level: &RuntimeLevel,
        camera: &CameraPose,
        view: WaterView,
    ) -> Option<usize> {
        if self.palettes.is_empty() {
            return None;
        }
        let [x, _, z] = camera.position;
        let at = MapPoint { x: f64::from(x), y: -f64::from(z) };
        let sector = level.point_sector(at).ok()?;
        let [above, between, below] = *self.of_sector.get(&sector)?;
        match view {
            WaterView::Above => above,
            WaterView::Between => between,
            WaterView::Below => below,
        }
    }

    /// The palettes to draw the view with under `colormap`, one of those that
    /// [`Self::at`] gives, in `PLAYPAL` order.
    #[must_use]
    pub fn palettes(&self, colormap: usize) -> Option<&[ViewPalette]> {
        self.palettes.get(colormap).map(Vec::as_slice)
    }
}

#[cfg(test)]
pub(crate) mod tests;
