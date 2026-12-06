use crustywad::ParseOptions;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
use std::sync::OnceLock;
use tracing::warn;

use crustywad::gfx::{Pnames, TextureX};

use super::picture::decode_pictures;

use super::{
    LumpName, Namespace, Palette, ResourceError, ResourceStore, WallTexture,
    WallTextureCatalog, diagnostic_palette_colors, diagnostic_picture,
    picture_dimensions, wall_texture,
};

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
