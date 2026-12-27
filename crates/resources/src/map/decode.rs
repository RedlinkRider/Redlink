//! Decodes a map together with the wall textures it names.

use std::sync::Arc;

use crustywad::map::{Map, MapAssembleError, MapGroup, MapWarning};
use crustywad::{ParseOptions, Wad};
use redlink_definitions::{CompatLevel, CompatOptions, GameDefinitions};
use tracing::warn;

use super::{DecodedMap, RawMapLump};
use crate::{
    LumpName, MapData, Palette, ResourceError, ResourceId, ResourceStore,
    WallTextureCatalog,
};

/// A decoded map with what building and drawing its level needs.
#[derive(Debug)]
pub struct LoadedMap {
    /// Shared geometry and original map lumps for rendering and inspection.
    pub map: Arc<DecodedMap>,
    /// The map's records, which the engine builds the level from, without
    /// [flags](GameDefinitions::thing_flags) newer than its WAD.
    pub data: MapData,
    /// The wall textures the map names.
    pub textures: WallTextureCatalog,
    /// The level the map's WAD was made for, from
    /// [`ResourceStore::compat_level`].
    pub compat_level: CompatLevel,
    /// What the WAD says in its `OPTIONS` lump, from
    /// [`ResourceStore::compat_options`].
    pub compat_options: CompatOptions,
    /// The actors, weapons and states the map is played with, from
    /// [`ResourceStore::definitions_for`].
    pub definitions: &'static GameDefinitions,
}

impl ResourceStore {
    /// Loads a map and its wall textures without progress reporting.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::MissingMap`] for an absent marker and a
    /// decoding error for invalid map or texture data.
    ///
    /// ```
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// fn inspect(store: &ResourceStore, name: LumpName) -> Result<(), Box<dyn std::error::Error>> {
    ///     let (palettes, palette) = store.decode_game_palettes()?;
    ///     let lighting = store.decode_game_colormaps()?;
    ///     println!("{} palettes and {} light rows", palettes.palettes().len(), lighting.maps().len());
    ///     let loaded = store.load_map(name, &palette)?;
    ///     let map = &loaded.map;
    ///     // The same textures, decoded again for a map already at hand.
    ///     let textures = store.decode_wall_textures_for_map(map, &palette)?;
    ///     assert_eq!(textures.len(), loaded.textures.len());
    ///     assert_eq!(map.vertex_count(), map.vertices().len());
    ///     assert_eq!(map.sector_count(), map.sectors().len());
    ///     assert_eq!(map.linedef_count(), map.linedefs().len());
    ///     assert_eq!(map.thing_count(), map.things().len());
    ///     for lump in map.source_lumps() {
    ///         println!("{} has {} bytes", lump.name(), lump.bytes().len());
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn load_map(
        &self,
        name: LumpName,
        palette: &Palette,
    ) -> Result<LoadedMap, ResourceError> {
        self.load_map_with_status(name, palette, &mut |_| {})
    }

    /// Finds and decodes the map `name` with the wall textures it names,
    /// decoding them with `palette`. `on_status` hears each stage as it
    /// begins. A stage notification does not imply success.
    ///
    /// ```
    /// use redlink_resources::{LoadedMap, LumpName, Palette, ResourceError, ResourceStore};
    ///
    /// fn load(
    ///     store: &ResourceStore,
    ///     name: LumpName,
    ///     palette: &Palette,
    /// ) -> Result<LoadedMap, ResourceError> {
    ///     store.load_map_with_status(name, palette, &mut |stage| println!("{stage}..."))
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::load_map`].
    pub fn load_map_with_status(
        &self,
        name: LumpName,
        palette: &Palette,
        on_status: &mut dyn FnMut(&'static str),
    ) -> Result<LoadedMap, ResourceError> {
        let marker =
            self.find_map(name).ok_or(ResourceError::MissingMap(name))?;
        on_status("Parsing map");
        let map = Arc::new(self.decode_map(marker)?);
        let definitions = self.definitions_for(marker);
        let mut data = map.map_data();
        for thing in &mut data.things {
            thing.flags = definitions.thing_flags(thing.flags);
        }
        on_status("Decoding map textures");
        let textures = self.decode_wall_textures_for_map(&map, palette)?;
        let compat_level = self.compat_level(marker);
        let compat_options = self.compat_options(marker);
        Ok(LoadedMap {
            map,
            data,
            textures,
            compat_level,
            compat_options,
            definitions,
        })
    }

    /// Strictly assembles one discovered map into renderer-neutral data,
    /// discarding only a malformed optional BLOCKMAP when necessary.
    /// See the [example](crate::DecodedMap).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, [`ResourceError::NotMap`] for a lump that is no map marker,
    /// or [`ResourceError::MapDecode`] for malformed map data.
    pub fn decode_map(
        &self,
        id: ResourceId,
    ) -> Result<DecodedMap, ResourceError> {
        let wad =
            self.wad(id.mount()).ok_or(ResourceError::InvalidResourceId(id))?;
        let group = wad
            .map_groups()
            .into_iter()
            .find(|group| group.marker_index == id.entry())
            .ok_or(ResourceError::NotMap(id))?;
        let source_lumps = std::iter::once(id.entry())
            .chain(group.data_indices.iter().copied())
            .map(|entry| source_lump(wad, entry))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| self.map_error(id, error))?;
        assemble_map(wad, &group)
            .map(|map| DecodedMap::from_source(map, source_lumps))
            .map_err(|error| self.map_error(id, error))
    }
}

fn source_lump(wad: &Wad, entry: usize) -> Result<RawMapLump, String> {
    let name = wad.lump(entry).map(|lump| lump.name()).ok_or_else(|| {
        format!("map group refers to missing source lump at entry {entry}")
    })?;
    let bytes = wad.lump_bytes(entry).ok_or_else(|| {
        format!(
            "map group source lump {name} at entry {entry} has no byte view"
        )
    })?;
    Ok(RawMapLump::new(name.to_owned(), bytes.to_vec()))
}

fn assemble_map(wad: &Wad, group: &MapGroup) -> Result<Map, MapAssembleError> {
    match Map::assemble(wad, group) {
        Ok(map) => Ok(map),
        Err(error) if is_blockmap_error(&error) => {
            let map = Map::assemble_with_options(
                wad,
                group,
                ParseOptions::lenient(),
            )?;
            if map.warnings().iter().all(is_blockmap_warning) {
                for warning in map.warnings() {
                    warn!(%warning, "discarded malformed optional map acceleration data");
                }
                Ok(map)
            } else {
                Err(error)
            }
        }
        Err(error) => Err(error),
    }
}

fn is_blockmap_error(error: &MapAssembleError) -> bool {
    matches!(
        error,
        MapAssembleError::MalformedBlockmap { .. }
            | MapAssembleError::BlockmapBlockOffset { .. }
            | MapAssembleError::UnterminatedBlockmapList { .. }
            | MapAssembleError::DanglingReference {
                referent: "linedef",
                from: "blockmap block",
                ..
            }
    )
}

fn is_blockmap_warning(warning: &MapWarning) -> bool {
    matches!(
        warning,
        MapWarning::MalformedBlockmap { .. }
            | MapWarning::BlockmapBlockOffset { .. }
            | MapWarning::UnterminatedBlockmapList { .. }
            | MapWarning::BlockmapListDangling { .. }
    )
}
