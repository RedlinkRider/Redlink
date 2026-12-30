//! Decodes the floor and ceiling flats of every mount.

use std::collections::HashMap;

use crustywad::ParseOptions;
use crustywad::gfx::Flat;

use super::{IndexedImage, coverage_bytes, sequence};
use crate::{LumpName, Namespace, ResourceError, ResourceId, ResourceStore};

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
    /// Borrows the winning flat for this name, if present.
    /// See the [example](Self::sequence).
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
    ///
    /// ```
    /// use redlink_resources::{ResourceStore, LumpName};
    ///
    /// fn inspect(store: &ResourceStore) -> Result<(), Box<dyn std::error::Error>> {
    ///     let flats = store.decode_flats()?;
    ///     let first = LumpName::parse("NUKAGE1")?;
    ///     let last = LumpName::parse("NUKAGE3")?;
    ///     if let Some((number, names)) = flats.sequence(first, last) {
    ///         for (offset, name) in names.iter().enumerate() {
    ///             if let Some(image) = flats.get(*name) {
    ///                 println!("{}: {name}, {}x{}", number + offset, image.width, image.height);
    ///             }
    ///         }
    ///     }
    ///     let walls = store.decode_wall_textures()?;
    ///     let wall = LumpName::parse("STARTAN3")?;
    ///     if let (Some(height), Some(image)) = (walls.height(wall), walls.get(wall)) {
    ///         assert_eq!(height, image.height);
    ///         assert_eq!(walls.side_height(Some(wall)), Some(height));
    ///     }
    ///     let (first, last) = (LumpName::parse("BLODGR1")?, LumpName::parse("BLODGR4")?);
    ///     if let Some((number, names)) = walls.sequence(first, last) {
    ///         println!("textures {number} to {}", number + names.len() - 1);
    ///     }
    ///     // A side without a texture has the height of the first one.
    ///     assert_eq!(walls.side_height(None), walls.first_height());
    ///     assert_eq!(walls.is_empty(), walls.len() == 0);
    ///     Ok(())
    /// }
    /// ```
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

impl ResourceStore {
    /// Strictly decodes all resolved entries in the flat namespace. Lumps of
    /// another size than a flat's are skipped.
    /// See the [example](crate::FlatCatalog::sequence).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::GraphicsDecode`] for the first flat that
    /// cannot be decoded.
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

    /// Strictly decodes a classic 64×64 Doom flat entry.
    /// See the [example](crate::PaletteSet).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a lump of another
    /// size.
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
            colors: None,
        })
    }
}
