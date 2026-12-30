//! Composes wall textures from their patches.

use crustywad::ParseOptions;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tracing::warn;

use crustywad::gfx::{Pnames, TextureDef, TextureX};

use super::picture::decode_pictures;

use super::{
    IndexedImage, Palette, checked_picture_dimensions,
    diagnostic_palette_colors, diagnostic_picture, picture_dimensions,
    sequence,
};
use crate::{
    LumpName, MountId, Namespace, ResourceError, ResourceId, ResourceStore,
};

/// Boom's line that makes others translucent.
const TRANSLUCENT_LINE: i32 = 260;
/// Boom's line that gives sectors deep water.
const DEEP_WATER_LINE: i32 = 242;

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
    /// The latest mount that one of its patches is from.
    newest_patch: Option<MountId>,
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
        let mut image = IndexedImage {
            width: self.width,
            height: self.height,
            left_offset: 0,
            top_offset: 0,
            pixels: vec![0; pixel_count],
            coverage: vec![0; pixel_count],
            colors: None,
        };
        let mut patches_shown = self
            .placements
            .iter()
            .filter_map(|it| patches.get(it.patch)?.as_ref());
        if patches_shown.any(|patch| patch.colors.is_some()) {
            image.colors = Some(vec![[0; 4]; pixel_count]);
        }
        for placement in &self.placements {
            if let Some(Some(patch)) = patches.get(placement.patch) {
                composite_patch(&mut image, patch, *placement);
            }
        }
        image
    }
}

/// Patch pictures in the order they are first needed, each listed once.
#[derive(Default)]
struct PatchSlots {
    ids: Vec<ResourceId>,
    slots: HashMap<ResourceId, usize>,
}

impl PatchSlots {
    /// Position of this patch in `ids`, appending it on first use.
    fn slot(&mut self, id: ResourceId) -> usize {
        *self.slots.entry(id).or_insert_with(|| {
            self.ids.push(id);
            self.ids.len() - 1
        })
    }
}

/// Validated `TEXTUREx` definitions whose patches are not decoded yet.
#[derive(Default)]
struct Definitions {
    textures: HashMap<LumpName, WallTexture>,
    order: Vec<LumpName>,
    patches: PatchSlots,
}

/// A patch that a map names directly as a wall texture.
struct DirectPatch {
    name: LumpName,
    id: ResourceId,
    slot: usize,
}

impl WallTextureCatalog {
    /// Returns the composed texture with this normalized name, composing it on
    /// first request. See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn get(&self, name: LumpName) -> Option<&IndexedImage> {
        let texture = self.textures.get(&name)?;
        Some(texture.image.get_or_init(|| texture.compose(&self.patches)))
    }

    /// The WAD that brings the texture's pixels: the latest mounted of those
    /// that bring its patches.
    ///
    /// ```
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// fn painted_by(store: &ResourceStore, texture: LumpName) -> Option<&str> {
    ///     let source = store.decode_wall_textures().ok()?.source(texture)?;
    ///     store.mount_source(source)
    /// }
    /// ```
    #[must_use]
    pub fn source(&self, name: LumpName) -> Option<MountId> {
        self.textures.get(&name)?.newest_patch
    }

    /// Texture height from the definition, without composing any pixels.
    /// See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn height(&self, name: LumpName) -> Option<u16> {
        self.textures.get(&name).map(|texture| texture.height)
    }

    /// Height of the texture at classic texture index zero.
    /// See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn first_height(&self) -> Option<u16> {
        self.order.first().and_then(|&name| self.height(name))
    }

    /// Height of the texture a side names, or of the texture at index zero when
    /// it names none, as the original reads texture 0.
    /// See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn side_height(&self, name: Option<LumpName>) -> Option<u16> {
        name.map_or_else(|| self.first_height(), |name| self.height(name))
    }

    /// Textures from `first` to `last` inclusive in definition order, with
    /// the position of `first`. Classic animations name such a range by
    /// its ends. `None` when either is absent or `last` precedes `first`.
    ///
    /// Definition order is `TEXTURE1` then `TEXTURE2` of each mount in mount
    /// order; a name keeps the position of its first definition.
    /// See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn sequence(
        &self,
        first: LumpName,
        last: LumpName,
    ) -> Option<(usize, &[LumpName])> {
        sequence(&self.order, first, last)
    }

    /// Number of resolved texture definitions.
    /// See the [example](crate::FlatCatalog::sequence).
    #[must_use]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether no texture definitions were found.
    /// See the [example](crate::FlatCatalog::sequence).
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
    /// pictures follow normal later-mount override precedence. A patch that
    /// cannot be decoded is logged and gives a diagnostic texture.
    /// See the [example](crate::FlatCatalog::sequence).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::GraphicsDecode`] for malformed `PNAMES` or
    /// `TEXTUREx` lumps.
    pub fn decode_wall_textures(
        &self,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_internal(None, None)
    }

    /// Builds the wall-texture catalog and supplies direct patch pictures for
    /// this map's names that have no `TEXTUREx` definition.
    /// See the [example](Self::load_map).
    ///
    /// # Errors
    ///
    /// Fails as [`Self::decode_wall_textures`] does.
    pub fn decode_wall_textures_for_map(
        &self,
        map: &crate::DecodedMap,
        palette: &Palette,
    ) -> Result<WallTextureCatalog, ResourceError> {
        self.decode_wall_textures_internal(Some(palette), Some(map))
    }

    pub(crate) fn decode_wall_textures_internal(
        &self,
        palette: Option<&Palette>,
        map: Option<&crate::DecodedMap>,
    ) -> Result<WallTextureCatalog, ResourceError> {
        let mut definitions = self.wall_texture_definitions()?;
        let direct_patches = map.map_or_else(Vec::new, |map| {
            self.direct_patches(map, &mut definitions)
        });
        let Definitions { mut textures, mut order, patches } = definitions;

        let patches = decode_patches(self, &patches.ids, palette);
        let diagnostic_colors = diagnostic_palette_colors(palette);
        for texture in textures.values_mut() {
            if texture.placements.iter().any(|placement| {
                patches.get(placement.patch).is_some_and(Option::is_none)
            }) {
                texture.diagnostic = Some(diagnostic_colors);
            }
        }
        for direct in direct_patches {
            let Some(patch) = patches.get(direct.slot) else {
                return Err(ResourceError::InvalidResourceId(direct.id));
            };
            let texture = self.direct_wall_texture(
                direct.id,
                patch.as_ref(),
                diagnostic_colors,
            )?;
            textures.insert(direct.name, texture);
            order.push(direct.name);
        }
        Ok(WallTextureCatalog { textures, patches, order })
    }

    /// Reads the texture definitions of every mount, in mount order.
    fn wall_texture_definitions(&self) -> Result<Definitions, ResourceError> {
        let mut definitions = Definitions::default();
        let mut active_pnames: Option<Vec<LumpName>> = None;
        for mount in self.mount_ids() {
            let Some(entries) = self.mount_entries(mount) else {
                continue;
            };
            let entries: Vec<_> = entries.collect();
            if let Some(names) = self.patch_names(&entries)? {
                active_pnames = Some(names);
            }
            for id in entries {
                let info = self
                    .info(id)
                    .ok_or(ResourceError::InvalidResourceId(id))?;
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
                self.read_texture_lump(id, pnames, &mut definitions)?;
            }
        }
        Ok(definitions)
    }

    /// Reads the last `PNAMES` among one mount's entries.
    fn patch_names(
        &self,
        entries: &[ResourceId],
    ) -> Result<Option<Vec<LumpName>>, ResourceError> {
        let Some(id) = entries.iter().copied().rev().find(|id| {
            self.info(*id).is_some_and(|info| {
                info.namespace == Namespace::Global
                    && info.name.as_str() == "PNAMES"
            })
        }) else {
            return Ok(None);
        };
        Pnames::parse(self.bytes(id)?, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "PNAMES", error))?
            .names()
            .iter()
            .map(|name| LumpName::parse(name))
            .collect::<Result<_, _>>()
            .map(Some)
            .map_err(|error| self.graphics_error(id, "PNAMES", error))
    }

    /// Adds the definitions of one `TEXTURE1` or `TEXTURE2` lump.
    fn read_texture_lump(
        &self,
        id: ResourceId,
        pnames: &[LumpName],
        definitions: &mut Definitions,
    ) -> Result<(), ResourceError> {
        let parsed = TextureX::parse(self.bytes(id)?, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "TEXTUREx", error))?;
        for definition in parsed.textures() {
            let name = LumpName::parse(&definition.name).map_err(|error| {
                self.graphics_error(id, "texture name", error)
            })?;
            let texture = wall_texture(
                self,
                definition,
                pnames,
                &mut definitions.patches,
            )
            .map_err(|error| self.graphics_error(id, "wall texture", error))?;
            if definitions.textures.insert(name, texture).is_none() {
                definitions.order.push(name);
            }
        }
        Ok(())
    }

    /// The names of mixing tables, colormaps and songs that lines give in place
    /// of textures. They count as no texture. Source: Boom's lines 260 and 242
    /// in `P_LoadSideDefs2`, and ID24's that change the music
    /// or color sectors.
    fn table_names(&self, map: &crate::DecodedMap) -> HashSet<LumpName> {
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let colormap = |name: Option<LumpName>| {
            name.filter(|&name| self.names_colormap(name))
        };
        map.linedefs()
            .filter_map(|line| Some((line.special, sidedefs.get(line.front?)?)))
            .flat_map(|(special, side)| match special {
                TRANSLUCENT_LINE => {
                    let table = side
                        .middle
                        .filter(|&name| self.names_mixing_table(name));
                    [table, None, None]
                }
                DEEP_WATER_LINE => {
                    [side.upper, side.middle, side.lower].map(colormap)
                }
                2057..=2068 | 2087..=2098 => {
                    let song = |name: Option<LumpName>| {
                        name.filter(|&name| {
                            self.find(Namespace::Global, name).is_some()
                        })
                    };
                    [song(side.upper), song(side.lower), None]
                }
                2075..=2081 => {
                    [colormap(side.upper), colormap(side.lower), None]
                }
                _ => [None; 3],
            })
            .flatten()
            .collect()
    }

    /// Finds the patches for this map's texture names without a definition.
    fn direct_patches(
        &self,
        map: &crate::DecodedMap,
        definitions: &mut Definitions,
    ) -> Vec<DirectPatch> {
        let mut seen = self.table_names(map);
        map.sidedefs()
            .flat_map(|side| [side.upper, side.lower, side.middle])
            .flatten()
            .filter(|name| !definitions.textures.contains_key(name))
            .filter(|name| seen.insert(*name))
            .filter_map(|name| {
                let Some(id) = self.find_latest_patch(name) else {
                    // Walls can show flats, which have a catalog of their own.
                    if self.find(Namespace::Flats, name).is_none() {
                        warn!(
                            map = map.name(),
                            texture = %name,
                            "no such wall texture; drawing the walls without one"
                        );
                    }
                    return None;
                };
                let slot = definitions.patches.slot(id);
                Some(DirectPatch { name, id, slot })
            })
            .collect()
    }

    /// Makes a texture of one patch, or of the diagnostic checker when the
    /// patch could not be decoded.
    fn direct_wall_texture(
        &self,
        id: ResourceId,
        patch: Option<&IndexedImage>,
        diagnostic_colors: (u8, u8),
    ) -> Result<WallTexture, ResourceError> {
        let image = match patch {
            Some(image) => image.clone(),
            None => {
                let (width, height) =
                    picture_dimensions(self.bytes(id)?).unwrap_or((64, 64));
                diagnostic_picture(width, height, diagnostic_colors)
            }
        };
        if checked_picture_dimensions(image.width, image.height).is_none() {
            return Err(self.graphics_error(
                id,
                "direct wall texture",
                "picture dimensions exceed composite limits",
            ));
        }
        Ok(WallTexture {
            width: image.width,
            height: image.height,
            placements: Vec::new(),
            diagnostic: None,
            image: OnceLock::from(image),
            newest_patch: Some(id.mount()),
        })
    }
}

/// Decodes the patches in slot order, leaving `None` for those that fail.
fn decode_patches(
    store: &ResourceStore,
    ids: &[ResourceId],
    palette: Option<&Palette>,
) -> Vec<Option<IndexedImage>> {
    decode_pictures(store, ids, palette)
        .into_iter()
        .map(|decoded| {
            decoded
                .inspect_err(|error| {
                    warn!(%error, "wall texture picture could not be decoded; using a diagnostic texture");
                })
                .ok()
        })
        .collect()
}

/// Validates a texture definition and gives every patch it places a slot.
fn wall_texture(
    store: &ResourceStore,
    definition: &TextureDef,
    pnames: &[LumpName],
    patches: &mut PatchSlots,
) -> Result<WallTexture, String> {
    let name = &definition.name;
    let width = u16::try_from(definition.width).map_err(|_| {
        format!("{name} has invalid width {}", definition.width)
    })?;
    let height = u16::try_from(definition.height).map_err(|_| {
        format!("{name} has invalid height {}", definition.height)
    })?;
    checked_picture_dimensions(width, height).ok_or_else(|| {
        format!("{name} dimensions {width}x{height} exceed limits")
    })?;

    let mut placements = Vec::with_capacity(definition.patches.len());
    let mut newest_patch = None;
    for placement in &definition.patches {
        let index = usize::try_from(placement.patch).map_err(|_| {
            format!("{name} has negative PNAMES index {}", placement.patch)
        })?;
        let patch_name = *pnames.get(index).ok_or_else(|| {
            format!(
                "{name} references PNAMES index {index}, but only {} names exist",
                pnames.len()
            )
        })?;
        let patch_id =
            store.find_latest_patch(patch_name).ok_or_else(|| {
                format!(
                    "{name} references missing patch {}",
                    patch_name.as_str()
                )
            })?;
        newest_patch = newest_patch.max(Some(patch_id.mount()));
        placements.push(PatchPlacement {
            patch: patches.slot(patch_id),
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
        newest_patch,
    })
}

/// Draws the covered pixels of a patch that lie inside the target.
fn composite_patch(
    target: &mut IndexedImage,
    patch: &IndexedImage,
    placement: PatchPlacement,
) {
    let target_width = usize::from(target.width);
    let inside = |origin: i32, offset: u16, size: u16| {
        usize::try_from(origin + i32::from(offset))
            .ok()
            .filter(|at| *at < usize::from(size))
    };
    for patch_y in 0..patch.height {
        let Some(y) = inside(placement.y, patch_y, target.height) else {
            continue;
        };
        for patch_x in 0..patch.width {
            let patch_at = usize::from(patch_y) * usize::from(patch.width)
                + usize::from(patch_x);
            if patch.coverage.get(patch_at).is_none_or(|alpha| *alpha == 0) {
                continue;
            }
            let Some(x) = inside(placement.x, patch_x, target.width) else {
                continue;
            };
            let target_at = y * target_width + x;
            if let (Some(pixel), Some(alpha), Some(patch_pixel)) = (
                target.pixels.get_mut(target_at),
                target.coverage.get_mut(target_at),
                patch.pixels.get(patch_at),
            ) {
                *pixel = *patch_pixel;
                *alpha = 255;
            }
            if let Some(color) =
                target.colors.as_mut().and_then(|it| it.get_mut(target_at))
            {
                let own = patch.colors.as_ref().and_then(|it| it.get(patch_at));
                *color = own.copied().unwrap_or_default();
            }
        }
    }
}
