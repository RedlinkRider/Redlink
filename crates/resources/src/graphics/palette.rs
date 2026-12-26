//! Decodes `PLAYPAL` palettes and `COLORMAP` tables.

use crustywad::ParseOptions;
use crustywad::gfx::{Colormap, Playpal};

use crate::{ResourceError, ResourceId, ResourceStore};

/// One 256-color RGB palette decoded from a Doom `PLAYPAL` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Palette {
    colors: [[u8; 3]; 256],
}

impl Palette {
    /// Returns the RGB color assigned to a palette index. See the
    /// [example](crate::PaletteSet).
    #[must_use]
    #[expect(
        clippy::indexing_slicing,
        reason = "every u8 value is a valid index into a 256-entry palette"
    )]
    pub fn color(&self, index: u8) -> [u8; 3] {
        self.colors[usize::from(index)]
    }

    /// Returns the index of the closest color, the lowest one on a tie.
    pub(super) fn nearest(&self, color: [u8; 3]) -> u8 {
        (0..=u8::MAX)
            .min_by_key(|&index| {
                color
                    .into_iter()
                    .zip(self.color(index))
                    .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
                    .sum::<u32>()
            })
            .unwrap_or(0)
    }
}

/// Every palette contained in a Doom `PLAYPAL` lump, in source order.
///
/// Pictures hold palette indices. A light table replaces an index, and the
/// palette gives it a color:
///
/// ```no_run
/// use redlink_resources::{LumpName, Namespace, ResourceStore};
///
/// let (store, _) = ResourceStore::mount_iwad("DOOM2.WAD")?;
/// let find = |namespace, name| {
///     let name = LumpName::parse(name).ok()?;
///     store.find(namespace, name)
/// };
/// let playpal = find(Namespace::Global, "PLAYPAL").ok_or("no PLAYPAL")?;
/// let palettes = store.decode_palette_set(playpal)?;
/// let palette = palettes.palettes().first().ok_or("no palette")?;
/// let colormap = find(Namespace::Global, "COLORMAP").ok_or("no COLORMAP")?;
/// let light = store.decode_colormaps(colormap)?;
///
/// let flat = find(Namespace::Flats, "FLOOR4_8").ok_or("no flat")?;
/// let flat = store.decode_flat(flat)?;
/// if let (Some(&index), Some(dim)) = (flat.pixels.first(), light.maps().get(16)) {
///     println!("{:?}", palette.color(dim[usize::from(index)]));
/// }
///
/// // A Doom picture holds indices. A PNG needs the palette to find them.
/// let sprite = find(Namespace::Sprites, "TROOA1").ok_or("no sprite")?;
/// println!("{} columns", store.decode_picture(sprite)?.width);
/// let picture = find(Namespace::Global, "TITLEPIC").ok_or("no picture")?;
/// let title = store.decode_picture_with_palette(picture, palette)?;
/// println!("{}x{}", title.width, title.height);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaletteSet {
    palettes: Vec<Palette>,
}

impl PaletteSet {
    /// Returns the decoded palettes in source order. See the [example](Self).
    #[must_use]
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }
}

/// Palette-index remapping tables decoded from a Doom `COLORMAP` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColormapSet {
    pub(super) maps: Vec<[u8; 256]>,
}

impl ColormapSet {
    /// Returns the tables in source order, at least 32 of them.
    ///
    /// Classic lumps hold 34: light levels from brightest (0) to darkest (31),
    /// the invulnerability map and an all-black map. Each table maps a palette
    /// index to the index drawn in its place.
    /// See the [example](crate::PaletteSet).
    #[must_use]
    pub fn maps(&self) -> &[[u8; 256]] {
        &self.maps
    }
}

impl ResourceStore {
    /// Decodes a `PLAYPAL` entry without exposing parser types. Bytes after the
    /// last whole palette are ignored, as vanilla never reads them.
    /// See the [example](crate::PaletteSet).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a lump shorter than
    /// one palette.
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
    /// See the [example](crate::PaletteSet).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a lump shorter than
    /// the 32 light tables.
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
