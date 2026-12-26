//! Finds the colormaps that a map names, beside the game's `COLORMAP`.
//!
//! Boom reads the lumps between `C_START` and `C_END` as colormaps and brings
//! one of its own, `WATERMAP`. Source: `R_InitColormaps` and
//! `R_ColormapNumForName`; only the facts are used. Redlink makes its own
//! `WATERMAP`, which was never compared with Boom's.

use super::{ColormapSet, Palette};
use crate::{LumpName, Namespace, ResourceStore};

const WATERMAP: &str = "WATERMAP";
const LIGHT_ROWS: usize = 32;
/// The color that water gives to white, and to other colors by how light
/// they are: 256 is full strength. Half of each color stays its own.
const WATER_TINT: [u32; 3] = [90, 256, 154];

impl ResourceStore {
    /// The colormap that a map names `name`, with as many tables as
    /// `game`, the game's own. `None` if there is none, or for `COLORMAP`,
    /// which stands for the game's.
    ///
    /// If no WAD brings the `WATERMAP` of Boom, it is made from `game`, with a
    /// green tint in the colors of `palette`. Tables that a short lump lacks
    /// are the game's.
    ///
    /// ```no_run
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// let (store, _) = ResourceStore::mount_iwad("DOOM2.WAD")?;
    /// let (_, palette) = store.decode_game_palettes()?;
    /// let game = store.decode_game_colormaps()?;
    /// let named = |name| Some(store.named_colormap(LumpName::parse(name).ok()?, &palette, &game));
    ///
    /// let water = named("WATERMAP").flatten().ok_or("no water")?;
    /// assert_eq!(water.maps().len(), game.maps().len());
    /// assert_eq!(named("COLORMAP"), Some(None));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn named_colormap(
        &self,
        name: LumpName,
        palette: &Palette,
        game: &ColormapSet,
    ) -> Option<ColormapSet> {
        if let Some(id) = self.find(Namespace::Colormaps, name) {
            let (tables, _) = self.bytes(id).ok()?.as_chunks::<256>();
            let missing = game.maps.iter().skip(tables.len());
            let maps = tables.iter().chain(missing).copied();
            return Some(ColormapSet {
                maps: maps.take(game.maps.len()).collect(),
            });
        }
        (name.as_str() == WATERMAP).then(|| water_colormap(palette, game))
    }

    /// Whether `name` stands for a colormap where a map may name one.
    pub(super) fn names_colormap(&self, name: LumpName) -> bool {
        matches!(name.as_str(), "COLORMAP" | WATERMAP)
            || self.find(Namespace::Colormaps, name).is_some()
    }
}

/// The light rows of `game`, seen through water. The tables after them stay,
/// such as the inverse greys of invulnerability.
fn water_colormap(palette: &Palette, game: &ColormapSet) -> ColormapSet {
    let tinted: [u8; 256] = std::array::from_fn(|index| {
        let color = palette.color(index as u8).map(u32::from);
        let [red, green, blue] = color;
        let light = (red * 77 + green * 150 + blue * 29) / 256;
        let mut tint = WATER_TINT.map(|part| light * part / 256);
        for (part, own) in tint.iter_mut().zip(color) {
            *part = u32::midpoint(*part, own);
        }
        palette.nearest(tint.map(|part| part as u8))
    });
    let mut maps = game.maps.clone();
    for index in maps.iter_mut().take(LIGHT_ROWS).flatten() {
        *index = tinted.get(usize::from(*index)).copied().unwrap_or(*index);
    }
    ColormapSet { maps }
}
