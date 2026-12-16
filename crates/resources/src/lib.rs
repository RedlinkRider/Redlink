//! Ordered Doom resource mounting and lookup.
//!
//! This crate owns Redlink's resource-resolution policy. It deliberately does
//! not turn WAD records into gameplay, rendering, or audio runtime objects.

#![forbid(unsafe_code)]

mod definitions;
mod graphics;
mod iwad;
mod launch;
mod map;
mod map_titles;
mod png;
mod store;

pub use definitions::{AnimatedDefinition, SwitchDefinition};
pub use graphics::{
    ColormapSet, FlatCatalog, IndexedImage, Palette, PaletteSet,
    SpriteRotation, WallTextureCatalog,
};
pub use iwad::IwadProfile;
pub use launch::TextureDefinitions;
pub use map::{DecodedMap, LoadedMap, RawMapLump};
pub use redlink_definitions::{
    LumpName, LumpNameError, MapData, MapFormat, MapLinedef, MapNode,
    MapNodeChild, MapSector, MapSeg, MapSidedef, MapSubsector, MapThing,
    MapVertex, resolve_base_subsector_sector,
};
pub use store::{
    MountId, Namespace, ResourceError, ResourceId, ResourceInfo, ResourceStore,
    WadKind,
};

#[cfg(test)]
mod tests;
