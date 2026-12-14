use crustywad::ParseOptions;
use crustywad::gfx::{Colormap, Playpal};

use crate::{ResourceError, ResourceId, ResourceStore};

/// One 256-color RGB palette decoded from a Doom `PLAYPAL` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Palette {
    pub(super) colors: [[u8; 3]; 256],
}

impl Palette {
    /// Returns the RGB color assigned to a palette index.
    #[must_use]
    #[expect(
        clippy::indexing_slicing,
        reason = "every u8 value is a valid index into a 256-entry palette"
    )]
    pub fn color(&self, index: u8) -> [u8; 3] {
        self.colors[usize::from(index)]
    }
}

/// Every palette contained in a Doom `PLAYPAL` lump, in source order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaletteSet {
    palettes: Vec<Palette>,
}

impl PaletteSet {
    /// Returns the decoded palettes in source order.
    #[must_use]
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }
}

/// Palette-index remapping tables decoded from a Doom `COLORMAP` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColormapSet {
    maps: Vec<[u8; 256]>,
}

impl ColormapSet {
    /// Returns the tables in source order, at least 32 of them.
    ///
    /// Classic lumps hold 34: light levels from brightest (0) to darkest
    /// (31), the invulnerability map and an all-black map. Each table maps
    /// a palette index to the index drawn in its place.
    #[must_use]
    pub fn maps(&self) -> &[[u8; 256]] {
        &self.maps
    }
}

impl ResourceStore {
    /// Decodes a `PLAYPAL` entry without exposing parser types. Bytes after
    /// the last whole palette are ignored, as vanilla never reads them.
    pub fn decode_palette_set(
        &self,
        id: ResourceId,
    ) -> Result<PaletteSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let options = if bytes.len() >= 768 {
            ParseOptions::lenient()
        } else {
            ParseOptions::strict()
        };
        let playpal = Playpal::parse(bytes, &options)
            .map_err(|error| self.graphics_error(id, "PLAYPAL", error))?;
        let palettes = playpal
            .palettes()
            .iter()
            .map(|palette| Palette {
                colors: std::array::from_fn(|index| palette.rgb(index as u8)),
            })
            .collect();
        Ok(PaletteSet { palettes })
    }

    /// Decodes a `COLORMAP` entry without exposing parser types. Bytes after
    /// the last whole map are ignored, as vanilla never reads them.
    pub fn decode_colormaps(
        &self,
        id: ResourceId,
    ) -> Result<ColormapSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let options = if bytes.len() >= 8192 {
            ParseOptions::lenient()
        } else {
            ParseOptions::strict()
        };
        let colormap = Colormap::parse(bytes, &options)
            .map_err(|error| self.graphics_error(id, "COLORMAP", error))?;
        Ok(ColormapSet { maps: colormap.tables().to_vec() })
    }
}
