//! The colormaps that a level's lines give its sectors.

use std::collections::BTreeMap;

use redlink_engine::{LineAction, LineCrossing, RuntimeLevel, RuntimeSector};
use redlink_render::SceneAssets;
use redlink_resources::{
    DecodedMap, LumpName, Palette, PaletteSet, ResourceError, ResourceStore,
};
use tracing::warn;

/// Where the colormap table has the colormap that each line names for the
/// sectors with its tag. See the [crate example](crate).
#[derive(Clone, Debug, Default)]
pub struct SectorColormaps {
    /// The first row for a line and whether it was set off from the front.
    first_rows: BTreeMap<(usize, bool), u32>,
}

impl SectorColormaps {
    /// Those of a level whose lines color no sectors.
    pub(crate) const fn none() -> Self {
        Self { first_rows: BTreeMap::new() }
    }

    /// Decodes the colormaps that the lines of `level` name in place of their
    /// upper and lower textures, and adds them to `assets`. `map` is the map of
    /// the level, as it starts. Names of no colormap leave sectors as they are.
    /// Source: ID24's lines 2075 to 2081.
    ///
    /// # Errors
    ///
    /// Returns an error if a line names a colormap, but the game's
    /// `COLORMAP` is missing or malformed.
    pub fn decode(
        resources: &ResourceStore,
        map: &DecodedMap,
        level: &RuntimeLevel,
        palette: &Palette,
        palettes: &PaletteSet,
        assets: &mut SceneAssets,
    ) -> Result<Self, ResourceError> {
        if !names_sector_colormaps(level) {
            return Ok(Self::none());
        }
        let mut first_rows = BTreeMap::new();
        let game = resources.decode_game_colormaps()?;
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let mut added = BTreeMap::new();
        let mut first_row = |name: LumpName| {
            *added.entry(name).or_insert_with(|| {
                let colormap =
                    resources.named_colormap(name, palette, &game)?;
                let row = assets.add_colormap(&colormap, palette, palettes);
                if row.is_none() {
                    warn!(%name, "too many colormaps; leaving one out");
                }
                row
            })
        };
        for (index, line) in level.lines().enumerate() {
            let side = line.front_sidedef.and_then(|side| sidedefs.get(side));
            let Some(side) =
                side.filter(|_| line.special.action == LineAction::SetColormap)
            else {
                continue;
            };
            for (from_front, name) in [(true, side.upper), (false, side.lower)]
            {
                if let Some(row) = name.and_then(&mut first_row) {
                    first_rows.insert((index, from_front), row);
                }
            }
        }
        Ok(Self { first_rows })
    }

    /// The first row of the colormap that `sector` is drawn in: 0 for the
    /// view's.
    #[must_use]
    pub fn first_row(&self, sector: &RuntimeSector) -> u32 {
        sector
            .colormap
            .and_then(|LineCrossing { line, from_front }| {
                self.first_rows.get(&(line, from_front)).copied()
            })
            .unwrap_or(0)
    }

    /// The [`Self::first_row`] of every sector, for
    /// [`MapScene::set_sector_colormaps`].
    ///
    /// [`MapScene::set_sector_colormaps`]: redlink_render::mesh::MapScene::set_sector_colormaps
    pub fn first_rows<'a>(
        &'a self,
        level: &'a RuntimeLevel,
    ) -> impl Iterator<Item = u32> + 'a {
        level.sectors().map(|sector| self.first_row(sector))
    }
}

/// Whether a line of `level` can give sectors a colormap.
pub(crate) fn names_sector_colormaps(level: &RuntimeLevel) -> bool {
    level.lines().any(|line| line.special.action == LineAction::SetColormap)
}

#[cfg(test)]
mod tests;
