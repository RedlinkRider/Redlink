use crustywad::ParseOptions;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
use std::sync::OnceLock;
use tracing::warn;

use crustywad::gfx::{Pnames, TextureDef, TextureX};

use super::picture::decode_pictures;

use super::{
    IndexedImage, Palette, diagnostic_palette_colors, diagnostic_picture,
    picture_dimensions, sequence,
};
use crate::{LumpName, Namespace, ResourceError, ResourceId, ResourceStore};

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
                    let size =
                        picture_dimensions(self.bytes(id)?).unwrap_or((64, 64));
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
}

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

// Keep destination buffers, dimensions, and patch origin explicit.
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
