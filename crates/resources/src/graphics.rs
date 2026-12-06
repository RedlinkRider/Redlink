use crustywad::ParseOptions;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::resume_unwind;
use std::sync::OnceLock;
use tracing::warn;

use crustywad::gfx::{
    Colormap, Flat, Picture, Playpal, Pnames, TextureDef, TextureX,
};

use crate::{LumpName, Namespace, ResourceError, ResourceId, ResourceStore};

/// One 256-color RGB palette decoded from a Doom `PLAYPAL` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Palette {
    colors: [[u8; 3]; 256],
}

impl Palette {
    /// Returns the RGB color assigned to a palette index.
    #[must_use]
    #[allow(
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

/// Renderer-neutral, row-major indexed pixels and their coverage.
///
/// A covered pixel contains an index into a [`Palette`]. An uncovered pixel
/// is transparent; its stored index has no meaning.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedImage {
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// Horizontal draw offset used by Doom pictures and sprites.
    pub left_offset: i16,
    /// Vertical draw offset used by Doom pictures and sprites.
    pub top_offset: i16,
    /// Row-major palette indices.
    pub pixels: Vec<u8>,
    /// Row-major coverage bytes: 255 is opaque and 0 is transparent.
    pub coverage: Vec<u8>,
}

impl IndexedImage {
    /// Expands this indexed image into row-major RGBA8 pixels.
    #[must_use]
    pub fn to_rgba(&self, palette: &Palette) -> RgbaImage {
        let mut pixels =
            Vec::with_capacity(self.pixels.len().saturating_mul(4));
        for (index, coverage) in self.pixels.iter().zip(&self.coverage) {
            if *coverage != 0 {
                let [red, green, blue] = palette.color(*index);
                pixels.extend_from_slice(&[red, green, blue, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
        RgbaImage { width: self.width, height: self.height, pixels }
    }
}

/// Renderer-neutral, row-major RGBA8 pixels suitable for a future GPU upload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// Four bytes per pixel in red, green, blue, alpha order.
    pub pixels: Vec<u8>,
}

/// Mount-aware collection of classic Doom wall textures.
///
/// Later texture definitions replace earlier definitions with the same name.
/// Patch pictures resolve through the final mounted resource namespace, so a
/// PWAD can reference or replace an IWAD patch without merging WAD bytes.
///
/// Definitions are validated and their patches decoded when the catalog is
/// built; a texture is composed the first time it is requested, since a map
/// uses only some of the textures its WADs define.
#[derive(Clone, Debug, Default)]
pub struct WallTextureCatalog {
    textures: HashMap<LumpName, WallTexture>,
    /// Decoded patches, shared by the textures that place them. Failed
    /// pictures keep their slots so later patch references retain their index.
    patches: Vec<Option<IndexedImage>>,
    /// Names in the order they were first defined.
    order: Vec<LumpName>,
}

/// A validated wall texture definition and, once requested, its image.
#[derive(Clone, Debug)]
struct WallTexture {
    width: u16,
    height: u16,
    placements: Vec<PatchPlacement>,
    /// Palette-index colors for the opaque diagnostic checker when decoding
    /// one of this texture's patch pictures failed.
    diagnostic: Option<(u8, u8)>,
    image: OnceLock<IndexedImage>,
}

/// One patch of a wall texture: an index into the catalog's patches and
/// the patch's top-left corner in the texture.
#[derive(Clone, Copy, Debug)]
struct PatchPlacement {
    patch: usize,
    x: i32,
    y: i32,
}

impl WallTexture {
    fn compose(&self, patches: &[Option<IndexedImage>]) -> IndexedImage {
        if let Some(colors) = self.diagnostic {
            return diagnostic_picture(self.width, self.height, colors);
        }
        let pixel_count = usize::from(self.width) * usize::from(self.height);
        let mut pixels = vec![0; pixel_count];
        let mut coverage = vec![0; pixel_count];
        for placement in &self.placements {
            if let Some(Some(patch)) = patches.get(placement.patch) {
                composite_patch(
                    &mut pixels,
                    &mut coverage,
                    self.width,
                    self.height,
                    patch,
                    placement.x,
                    placement.y,
                );
            }
        }
        IndexedImage {
            width: self.width,
            height: self.height,
            left_offset: 0,
            top_offset: 0,
            pixels,
            coverage,
        }
    }
}

/// Mount-aware collection of decoded classic Doom flats.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FlatCatalog {
    flats: HashMap<LumpName, IndexedImage>,
    /// Names in mount and directory order of the lumps that define them.
    order: Vec<LumpName>,
    /// Classic flat number of each flat: the lumps between its mount's
    /// `F_START` and the flat, nested markers included. A flat of a mount
    /// without `F_START` gets its position in `order` instead.
    numbers: HashMap<LumpName, usize>,
}

impl FlatCatalog {
    #[must_use]
    pub fn get(&self, name: LumpName) -> Option<&IndexedImage> {
        self.flats.get(&name)
    }

    /// Flats from `first` to `last` inclusive in directory order, with the
    /// classic flat number of `first`: the count of lumps between its
    /// mount's `F_START` and it, nested markers included. A mount that
    /// marks its flats only with `FF_START`, which the original cannot
    /// load, has no such count; its flats report their position among all
    /// flats, which shifts only the frame an animation starts on. Classic
    /// animations name such a range by its ends. `None` when either is
    /// absent or `last` precedes `first`.
    #[must_use]
    pub fn sequence(
        &self,
        first: LumpName,
        last: LumpName,
    ) -> Option<(usize, &[LumpName])> {
        let (_, names) = sequence(&self.order, first, last)?;
        Some((*self.numbers.get(&first)?, names))
    }
}

fn sequence(
    order: &[LumpName],
    first: LumpName,
    last: LumpName,
) -> Option<(usize, &[LumpName])> {
    let start = order.iter().position(|name| *name == first)?;
    let end = order.iter().position(|name| *name == last)?;
    if end < start {
        return None;
    }
    Some((start, order.get(start..=end)?))
}

impl WallTextureCatalog {
    /// Returns the composed texture with this normalized name, composing
    /// it on first request.
    #[must_use]
    pub fn get(&self, name: LumpName) -> Option<&IndexedImage> {
        let texture = self.textures.get(&name)?;
        Some(texture.image.get_or_init(|| texture.compose(&self.patches)))
    }

    /// Texture height from the definition, without composing any pixels.
    #[must_use]
    pub fn height(&self, name: LumpName) -> Option<u16> {
        self.textures.get(&name).map(|texture| texture.height)
    }

    /// Height of the texture at classic texture index zero.
    #[must_use]
    pub fn first_height(&self) -> Option<u16> {
        self.order.first().and_then(|&name| self.height(name))
    }

    /// Textures from `first` to `last` inclusive in definition order, with
    /// the position of `first`. Classic animations name such a range by
    /// its ends. `None` when either is absent or `last` precedes `first`.
    ///
    /// Definition order is `TEXTURE1` then `TEXTURE2` of each mount in
    /// mount order; a name keeps the position of its first definition.
    #[must_use]
    pub fn sequence(
        &self,
        first: LumpName,
        last: LumpName,
    ) -> Option<(usize, &[LumpName])> {
        sequence(&self.order, first, last)
    }

    /// Number of resolved texture definitions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether no texture definitions were found.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

impl ResourceStore {
    /// Strictly decodes all resolved entries in the flat namespace.
    pub fn decode_flats(&self) -> Result<FlatCatalog, ResourceError> {
        let mut flats = HashMap::new();
        let mut names = HashMap::new();
        for (name, id) in self.resolved_in_namespace(Namespace::Flats) {
            if self.info(id).is_none_or(|info| info.length != 64 * 64) {
                continue;
            }
            flats.insert(name, self.decode_flat(id)?);
            names.insert(id, name);
        }
        let mut order = Vec::new();
        let mut numbers = HashMap::new();
        for mount in self.mount_ids() {
            let Some(entries) = self.mount_entries(mount) else { continue };
            // Lumps seen since this mount's `F_START`, once it was seen.
            let mut since_start = None;
            for id in entries {
                let starts_flats = self
                    .info(id)
                    .is_some_and(|info| info.name.as_str() == "F_START");
                if starts_flats {
                    since_start = Some(0_usize);
                    continue;
                }
                if let Some(name) = names.get(&id) {
                    numbers.insert(*name, since_start.unwrap_or(order.len()));
                    order.push(*name);
                }
                if let Some(count) = since_start.as_mut() {
                    *count += 1;
                }
            }
        }
        Ok(FlatCatalog { flats, order, numbers })
    }
    /// Strictly builds the mounted classic Doom wall-texture namespace.
    ///
    /// Each mount's most recent `PNAMES` table applies to that mount's
    /// `TEXTURE1` and `TEXTURE2` definitions. When a mount omits `PNAMES`, the
    /// most recent earlier table remains active. Texture definitions and patch
    /// pictures follow normal later-mount override precedence.
    pub fn decode_wall_textures(
        &self,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_with_optional_palette(None)
    }

    /// Strictly builds the mounted classic Doom wall-texture namespace using
    /// `palette` when a patch picture is a PNG resource.
    pub fn decode_wall_textures_with_palette(
        &self,
        palette: &Palette,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_with_optional_palette(Some(palette))
    }

    /// Builds the wall-texture catalog and supplies direct patch pictures for
    /// this map's names that have no `TEXTUREx` definition.
    pub fn decode_wall_textures_for_map(
        &self,
        map: &crate::DecodedMap,
        palette: &Palette,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_internal(Some(palette), Some(map))
    }

    fn decode_wall_textures_with_optional_palette(
        &self,
        palette: Option<&Palette>,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_internal(palette, None)
    }

    fn decode_wall_textures_internal(
        &self,
        palette: Option<&Palette>,
        map: Option<&crate::DecodedMap>,
    ) -> Result<WallTextureCatalog, ResourceError> {
        let options = ParseOptions::default();
        let mut active_pnames: Option<Vec<LumpName>> = None;
        let mut textures = HashMap::new();
        let mut order = Vec::new();
        // Patches are shared between textures; decode each once, after
        // every definition is validated.
        let mut patch_ids = Vec::new();
        let mut patch_slots = HashMap::new();
        let mut direct_patch_textures = Vec::new();
        let mut direct_patch_names = HashSet::new();

        for mount in self.mount_ids() {
            let Some(entries) = self.mount_entries(mount) else {
                continue;
            };
            let entries: Vec<_> = entries.collect();
            if let Some(id) = entries.iter().copied().rev().find(|id| {
                self.info(*id).is_some_and(|info| {
                    info.namespace == Namespace::Global
                        && info.name.as_str() == "PNAMES"
                })
            }) {
                let parsed = Pnames::parse(self.bytes(id)?, &options).map_err(
                    |error| self.graphics_error(id, "PNAMES", error),
                )?;
                let names = parsed
                    .names()
                    .iter()
                    .map(|name| LumpName::parse(name))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| {
                        self.graphics_error(id, "PNAMES", error)
                    })?;
                active_pnames = Some(names);
            }

            for id in entries {
                let Some(info) = self.info(id) else {
                    return Err(ResourceError::InvalidResourceId(id));
                };
                if info.namespace != Namespace::Global
                    || !matches!(info.name.as_str(), "TEXTURE1" | "TEXTURE2")
                {
                    continue;
                }
                let pnames = active_pnames.as_deref().ok_or_else(|| {
                    self.graphics_error(
                        id,
                        "wall textures",
                        "TEXTUREx is present without PNAMES",
                    )
                })?;
                let parsed = TextureX::parse(self.bytes(id)?, &options)
                    .map_err(|error| {
                        self.graphics_error(id, "TEXTUREx", error)
                    })?;
                for definition in parsed.textures() {
                    let name =
                        LumpName::parse(&definition.name).map_err(|error| {
                            self.graphics_error(id, "texture name", error)
                        })?;
                    let texture = wall_texture(
                        self,
                        id,
                        definition,
                        pnames,
                        (&mut patch_ids, &mut patch_slots),
                        options.limits.max_composite_pixels,
                    )?;
                    if textures.insert(name, texture).is_none() {
                        order.push(name);
                    }
                }
            }
        }

        if let Some(map) = map {
            for name in map.sidedefs().flat_map(|side| {
                [side.upper, side.lower, side.middle].into_iter().flatten()
            }) {
                if textures.contains_key(&name)
                    || !direct_patch_names.insert(name)
                {
                    continue;
                }
                let Some(id) = self.find_latest_patch(name) else {
                    continue;
                };
                let patch = match patch_slots.entry(id) {
                    Entry::Occupied(entry) => *entry.get(),
                    Entry::Vacant(entry) => {
                        patch_ids.push(id);
                        *entry.insert(patch_ids.len() - 1)
                    }
                };
                direct_patch_textures.push((name, patch, id));
            }
        }

        let patches = decode_pictures(self, &patch_ids, palette)
            .into_iter()
            .map(|decoded| match decoded {
                Ok(image) => Some(image),
                Err(error) => {
                    warn!(%error, "wall texture picture could not be decoded; using a diagnostic texture");
                    None
                }
            })
            .collect::<Vec<_>>();
        let diagnostic_colors = diagnostic_palette_colors(palette);
        for texture in textures.values_mut() {
            if texture.placements.iter().any(|placement| {
                patches.get(placement.patch).is_some_and(Option::is_none)
            }) {
                texture.diagnostic = Some(diagnostic_colors);
            }
        }
        for (name, patch, id) in direct_patch_textures {
            let Some(decoded) = patches.get(patch) else {
                return Err(ResourceError::InvalidResourceId(id));
            };
            let image = match decoded {
                Some(image) => image.clone(),
                None => {
                    let size = picture_dimensions(self.bytes(id)?)
                        .unwrap_or((64, 64));
                    diagnostic_picture(size.0, size.1, diagnostic_colors)
                }
            };
            let pixel_count =
                usize::from(image.width).checked_mul(usize::from(image.height));
            if pixel_count.is_none_or(|count| {
                count == 0 || count > options.limits.max_composite_pixels
            }) {
                return Err(self.graphics_error(
                    id,
                    "direct wall texture",
                    "picture dimensions exceed composite limits",
                ));
            }
            let texture = WallTexture {
                width: image.width,
                height: image.height,
                placements: Vec::new(),
                diagnostic: None,
                image: OnceLock::new(),
            };
            let _ = texture.image.set(image.clone());
            textures.insert(name, texture);
            order.push(name);
        }
        Ok(WallTextureCatalog { textures, patches, order })
    }

    /// Strictly decodes a `PLAYPAL` entry without exposing parser types.
    pub fn decode_palette_set(
        &self,
        id: ResourceId,
    ) -> Result<PaletteSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let playpal = Playpal::parse(bytes, &ParseOptions::default())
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

    /// Strictly decodes a `COLORMAP` entry without exposing parser types.
    pub fn decode_colormaps(
        &self,
        id: ResourceId,
    ) -> Result<ColormapSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let colormap = Colormap::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "COLORMAP", error))?;
        Ok(ColormapSet { maps: colormap.tables().to_vec() })
    }

    /// Strictly decodes a classic Doom picture or sprite entry.
    ///
    /// PNG pictures require [`Self::decode_picture_with_palette`].
    pub fn decode_picture(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        self.decode_picture_with_optional_palette(id, None)
    }

    /// Decodes a picture or sprite, using `palette` to index PNG resources.
    /// Classic Doom patch data already contains palette indices and ignores
    /// this argument.
    pub fn decode_picture_with_palette(
        &self,
        id: ResourceId,
        palette: &Palette,
    ) -> Result<IndexedImage, ResourceError> {
        self.decode_picture_with_optional_palette(id, Some(palette))
    }

    fn decode_picture_with_optional_palette(
        &self,
        id: ResourceId,
        palette: Option<&Palette>,
    ) -> Result<IndexedImage, ResourceError> {
        let bytes = self.bytes(id)?;
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            let palette = palette.ok_or_else(|| {
                self.graphics_error(
                    id,
                    "picture",
                    "PNG picture requires an explicit palette",
                )
            })?;
            return decode_png_picture(bytes, palette)
                .map_err(|error| self.graphics_error(id, "picture", error));
        }

        let picture = Picture::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "picture", error))?;
        if picture.height <= u8::MAX.into() {
            let image = picture.to_indexed();
            return Ok(IndexedImage {
                width: image.width,
                height: image.height,
                left_offset: picture.left_offset,
                top_offset: picture.top_offset,
                pixels: image.pixels,
                coverage: coverage_bytes(&image.mask),
            });
        }

        let image = decode_tall_picture(&picture, bytes)
            .map_err(|error| self.graphics_error(id, "picture", error))?;
        Ok(image)
    }

    /// Strictly decodes a classic 64×64 Doom flat entry.
    pub fn decode_flat(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        let bytes = self.bytes(id)?;
        let flat = Flat::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "flat", error))?;
        let image = flat.to_indexed();
        Ok(IndexedImage {
            width: image.width,
            height: image.height,
            left_offset: 0,
            top_offset: 0,
            pixels: image.pixels,
            coverage: coverage_bytes(&image.mask),
        })
    }
}

/// Maps any decoded PNG through PLAYPAL for the existing indexed renderer.
fn decode_png_picture(
    bytes: &[u8],
    palette: &Palette,
) -> Result<IndexedImage, String> {
    let image = crate::png::decode(bytes)?;
    let pixel_count = usize::from(image.width)
        .checked_mul(usize::from(image.height))
        .ok_or_else(|| "PNG pixel count overflowed".to_owned())?;
    let lookup = palette_lookup(palette);
    let mut pixels = Vec::with_capacity(pixel_count);
    let mut coverage = Vec::with_capacity(pixel_count);
    let (rgba_pixels, remainder) = image.pixels.as_chunks::<4>();
    if !remainder.is_empty() || rgba_pixels.len() != pixel_count {
        return Err("PNG RGBA pixel data is truncated".to_owned());
    }
    for &[red, green, blue, alpha] in rgba_pixels {
        let index = color_cube_index([red, green, blue]);
        pixels.push(lookup.get(index).copied().unwrap_or(0));
        coverage.push(alpha);
    }
    Ok(IndexedImage {
        width: image.width,
        height: image.height,
        left_offset: 0,
        top_offset: 0,
        pixels,
        coverage,
    })
}

/// Builds a bounded 5-bit-per-channel nearest-color lookup for PLAYPAL.
fn palette_lookup(palette: &Palette) -> Vec<u8> {
    let mut lookup = vec![0; 32 * 32 * 32];
    for red in 0..32_u8 {
        for green in 0..32_u8 {
            for blue in 0..32_u8 {
                let color = [red * 8 + 4, green * 8 + 4, blue * 8 + 4];
                let mut closest = (u32::MAX, 0_u8);
                for (index, candidate) in palette.colors.iter().enumerate() {
                    let distance = color
                        .iter()
                        .zip(candidate)
                        .map(|(channel, target)| {
                            let delta =
                                i32::from(*channel) - i32::from(*target);
                            (delta * delta) as u32
                        })
                        .sum();
                    if distance < closest.0 {
                        closest = (distance, u8::try_from(index).unwrap_or(0));
                    }
                }
                let index = usize::from(red) * 1024
                    + usize::from(green) * 32
                    + usize::from(blue);
                if let Some(slot) = lookup.get_mut(index) {
                    *slot = closest.1;
                }
            }
        }
    }
    lookup
}

fn color_cube_index([red, green, blue]: [u8; 3]) -> usize {
    usize::from(red >> 3) * 1024
        + usize::from(green >> 3) * 32
        + usize::from(blue >> 3)
}

/// Generates an opaque checkerboard that makes an undecodable picture visible
/// without leaving holes in the map.
fn diagnostic_picture(
    width: u16,
    height: u16,
    colors: (u8, u8),
) -> IndexedImage {
    let (width, height) =
        if checked_picture_dimensions(width, height, 1 << 24).is_some() {
            (width, height)
        } else {
            (64, 64)
        };
    let pixel_count = usize::from(width) * usize::from(height);
    let (dark, bright) = colors;
    let mut pixels = vec![dark; pixel_count];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let x = index % usize::from(width);
        let y = index / usize::from(width);
        if (x / 8 + y / 8) % 2 == 0 {
            *pixel = bright;
        }
    }
    IndexedImage {
        width,
        height,
        left_offset: 0,
        top_offset: 0,
        pixels,
        coverage: vec![u8::MAX; pixel_count],
    }
}

fn diagnostic_palette_colors(palette: Option<&Palette>) -> (u8, u8) {
    palette.map_or((0, u8::MAX), |palette| {
        (
            nearest_palette_index(palette, [0, 0, 0]),
            nearest_palette_index(palette, [255, 0, 255]),
        )
    })
}

fn nearest_palette_index(palette: &Palette, color: [u8; 3]) -> u8 {
    let mut closest = (u32::MAX, 0_u8);
    for (index, candidate) in palette.colors.iter().enumerate() {
        let distance = color
            .iter()
            .zip(candidate)
            .map(|(channel, target)| {
                let delta = i32::from(*channel) - i32::from(*target);
                (delta * delta) as u32
            })
            .sum();
        if distance < closest.0 {
            closest = (distance, u8::try_from(index).unwrap_or(0));
        }
    }
    closest.1
}

fn picture_dimensions(bytes: &[u8]) -> Option<(u16, u16)> {
    let (width, height) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        if bytes.get(12..16)? != b"IHDR" {
            return None;
        }
        let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        (u16::try_from(width).ok()?, u16::try_from(height).ok()?)
    } else {
        let width = u16::from_le_bytes(bytes.get(0..2)?.try_into().ok()?);
        let height = u16::from_le_bytes(bytes.get(2..4)?.try_into().ok()?);
        (width, height)
    };
    checked_picture_dimensions(width, height, 1 << 24)
}

fn checked_picture_dimensions(
    width: u16,
    height: u16,
    max_pixels: usize,
) -> Option<(u16, u16)> {
    usize::from(width)
        .checked_mul(usize::from(height))
        .filter(|count| width > 0 && height > 0 && *count <= max_pixels)
        .map(|_| (width, height))
}

/// Decodes pictures in order; native targets use available cores for
/// parallel decoding. Per-picture errors are retained for diagnostic fallback.
#[cfg(target_arch = "wasm32")]
fn decode_pictures(
    store: &ResourceStore,
    ids: &[ResourceId],
    palette: Option<&Palette>,
) -> Vec<Result<IndexedImage, ResourceError>> {
    ids.iter()
        .map(|id| store.decode_picture_with_optional_palette(*id, palette))
        .collect()
}

/// Decodes pictures in parallel on native targets, preserving source order.
#[cfg(not(target_arch = "wasm32"))]
fn decode_pictures(
    store: &ResourceStore,
    ids: &[ResourceId],
    palette: Option<&Palette>,
) -> Vec<Result<IndexedImage, ResourceError>> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = ids.len().div_ceil(threads).max(1);
    let decoded: Vec<Vec<_>> = std::thread::scope(|scope| {
        let workers: Vec<_> = ids
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|id| {
                            store.decode_picture_with_optional_palette(
                                *id, palette,
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| {
                worker.join().unwrap_or_else(|panic| resume_unwind(panic))
            })
            .collect()
    });
    decoded.into_iter().flatten().collect()
}

/// Decodes relative post offsets used by tall classic patches. `Picture::parse`
/// validates every column first; this pass rereads its post headers so empty
/// posts still advance the relative offset.
fn decode_tall_picture(
    picture: &Picture,
    bytes: &[u8],
) -> Result<IndexedImage, String> {
    let width = usize::from(picture.width);
    let height = usize::from(picture.height);
    let pixel_count = width.checked_mul(height).ok_or_else(|| {
        format!(
            "picture dimensions {}x{} overflow",
            picture.width, picture.height
        )
    })?;
    let mut pixels = vec![0; pixel_count];
    let mut coverage = vec![0; pixel_count];

    for column_index in 0..width {
        let table_start = 8 + column_index * 4;
        let offset_bytes =
            bytes.get(table_start..table_start + 4).ok_or_else(|| {
                format!("column {column_index} offset is outside the picture")
            })?;
        let raw_offset =
            i32::from_le_bytes(offset_bytes.try_into().map_err(|_| {
                format!("column {column_index} offset is truncated")
            })?);
        let mut position = usize::try_from(raw_offset).map_err(|_| {
            format!("column {column_index} has negative offset {raw_offset}")
        })?;
        let mut previous_top = None::<usize>;
        loop {
            let raw_top = *bytes.get(position).ok_or_else(|| {
                format!("column {column_index} has no terminator")
            })?;
            if raw_top == 0xFF {
                break;
            }
            let length =
                usize::from(*bytes.get(position + 1).ok_or_else(|| {
                    format!("column {column_index} has a truncated post header")
                })?);
            let top_delta = usize::from(raw_top);
            let top = match previous_top {
                Some(previous) if top_delta <= previous => previous + top_delta,
                _ => top_delta,
            };
            previous_top = Some(top);
            let end = top + length;
            if end > height {
                return Err(format!(
                    "column {column_index} resolved post at row {top} with length {} exceeds picture height {height}",
                    length
                ));
            }
            let pixel_start = position + 3;
            let post_pixels = bytes
                .get(pixel_start..pixel_start + length)
                .ok_or_else(|| {
                    format!("column {column_index} has truncated post pixels")
                })?;
            for (offset, &pixel) in post_pixels.iter().enumerate() {
                let index = (top + offset) * width + column_index;
                let Some((pixel_slot, coverage_slot)) =
                    pixels.get_mut(index).zip(coverage.get_mut(index))
                else {
                    return Err(format!(
                        "column {column_index} resolved pixel is outside the picture"
                    ));
                };
                *pixel_slot = pixel;
                *coverage_slot = 255;
            }
            position += 4 + length;
        }
    }

    Ok(IndexedImage {
        width: picture.width,
        height: picture.height,
        left_offset: picture.left_offset,
        top_offset: picture.top_offset,
        pixels,
        coverage,
    })
}

/// Validates a texture definition and gives every patch it places a slot
/// in `ids`, unless `slots` already maps that patch to one.
fn wall_texture(
    store: &ResourceStore,
    definition_id: ResourceId,
    definition: &TextureDef,
    pnames: &[LumpName],
    (ids, slots): (&mut Vec<ResourceId>, &mut HashMap<ResourceId, usize>),
    max_pixels: usize,
) -> Result<WallTexture, ResourceError> {
    let width = u16::try_from(definition.width).map_err(|_| {
        store.graphics_error(
            definition_id,
            "wall texture",
            format!(
                "{} has invalid width {}",
                definition.name, definition.width
            ),
        )
    })?;
    let height = u16::try_from(definition.height).map_err(|_| {
        store.graphics_error(
            definition_id,
            "wall texture",
            format!(
                "{} has invalid height {}",
                definition.name, definition.height
            ),
        )
    })?;
    usize::from(width)
        .checked_mul(usize::from(height))
        .filter(|count| *count > 0 && *count <= max_pixels)
        .ok_or_else(|| {
            store.graphics_error(
                definition_id,
                "wall texture",
                format!(
                    "{} dimensions {width}x{height} exceed limits",
                    definition.name
                ),
            )
        })?;
    let mut placements = Vec::with_capacity(definition.patches.len());
    for placement in &definition.patches {
        let patch_index = usize::try_from(placement.patch).map_err(|_| {
            store.graphics_error(
                definition_id,
                "wall texture",
                format!(
                    "{} has negative PNAMES index {}",
                    definition.name, placement.patch
                ),
            )
        })?;
        let patch_name = pnames.get(patch_index).copied().ok_or_else(|| {
            store.graphics_error(
                definition_id,
                "wall texture",
                format!(
                    "{} references PNAMES index {}, but only {} names exist",
                    definition.name,
                    placement.patch,
                    pnames.len()
                ),
            )
        })?;
        let patch_id =
            store.find_latest_patch(patch_name).ok_or_else(|| {
                store.graphics_error(
                    definition_id,
                    "wall texture",
                    format!(
                        "{} references missing patch {}",
                        definition.name,
                        patch_name.as_str()
                    ),
                )
            })?;
        let patch = match slots.entry(patch_id) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                ids.push(patch_id);
                *entry.insert(ids.len() - 1)
            }
        };
        placements.push(PatchPlacement {
            patch,
            x: i32::from(placement.origin_x),
            y: i32::from(placement.origin_y),
        });
    }

    Ok(WallTexture {
        width,
        height,
        placements,
        diagnostic: None,
        image: OnceLock::new(),
    })
}

#[allow(clippy::too_many_arguments)]
fn composite_patch(
    target_pixels: &mut [u8],
    target_coverage: &mut [u8],
    target_width: u16,
    target_height: u16,
    patch: &IndexedImage,
    origin_x: i32,
    origin_y: i32,
) {
    let target_width_usize = usize::from(target_width);
    for patch_y in 0..usize::from(patch.height) {
        for patch_x in 0..usize::from(patch.width) {
            let patch_at = patch_y * usize::from(patch.width) + patch_x;
            if patch.coverage.get(patch_at).copied().unwrap_or(0) == 0 {
                continue;
            }
            let Ok(patch_x_i32) = i32::try_from(patch_x) else {
                continue;
            };
            let Ok(patch_y_i32) = i32::try_from(patch_y) else {
                continue;
            };
            let x = origin_x + patch_x_i32;
            let y = origin_y + patch_y_i32;
            if x < 0
                || y < 0
                || x >= i32::from(target_width)
                || y >= i32::from(target_height)
            {
                continue;
            }
            let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
            else {
                continue;
            };
            let target_at = y * target_width_usize + x;
            if let (Some(target_pixel), Some(target_alpha), Some(patch_pixel)) = (
                target_pixels.get_mut(target_at),
                target_coverage.get_mut(target_at),
                patch.pixels.get(patch_at),
            ) {
                *target_pixel = *patch_pixel;
                *target_alpha = 255;
            }
        }
    }
}

fn coverage_bytes(mask: &[bool]) -> Vec<u8> {
    mask.iter().map(|covered| u8::from(*covered) * 255).collect()
}
