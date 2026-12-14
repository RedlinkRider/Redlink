use crustywad::map::{Map, MapAssembleError, MapGroup, MapWarning};
use crustywad::{ParseOptions, Wad};
use tracing::warn;

use super::{DecodedMap, RawMapLump};
use crate::{ResourceError, ResourceId, ResourceStore};

impl ResourceStore {
    /// Strictly assembles one discovered map into renderer-neutral data,
    /// discarding only a malformed optional BLOCKMAP when necessary.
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
