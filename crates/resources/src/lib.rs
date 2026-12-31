//! Ordered Doom resource mounting and lookup.
//!
//! This crate owns Redlink's resource-resolution policy. It deliberately does
//! not turn WAD records into gameplay, rendering, or audio runtime objects.

//!
//! Look up a map before decoding it. A missing marker is distinct from a
//! malformed map, which fails during decoding.
//!
//! ```no_run
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use redlink_resources::{LumpName, ResourceStore};
//!
//! let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
//! let marker = LumpName::parse("E1M1")?;
//! if let Some(id) = store.find_map(marker) {
//!     let map = store.decode_map(id)?;
//!     assert_eq!(map.name(), "E1M1");
//! }
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

mod audio;
mod checksum;
mod compat_level;
mod definitions;
pub mod dehacked;
mod demoloop;
mod finales;
mod gameconf;
mod genmidi;
mod graphics;
mod interlevels;
mod iwad;
mod json_lump;
mod launch;
mod load_list;
mod map;
mod map_text;
mod map_titles;
mod midi;
mod music;
mod patches;
mod png;
mod sbardef;
mod skydefs;
mod store;
mod translations;
mod umapinfo;

pub use audio::{DmxSound, MusEvent, MusEventKind, MusScore};
pub use checksum::WadIdentity;
pub use definitions::{AnimatedDefinition, SwitchDefinition};
pub use demoloop::DemoLoopPage;
pub use gameconf::{Executable, GameConf, GameMode};
pub use genmidi::{
    GenmidiBank, GenmidiInstrument, GenmidiOperator, GenmidiVoice,
};
pub use graphics::{
    ColormapSet, FlatCatalog, IndexedImage, Palette, PaletteSet,
    SpriteRotation, Translucency, WallTextureCatalog,
};
pub use iwad::IwadProfile;
pub use map::{DecodedMap, LoadedMap, RawMapLump};
pub use midi::{
    MidiChannelMessage, MidiEvent, MidiEventKind, MidiFormat,
    MidiFramesPerSecond, MidiScore, MidiTiming,
};
pub use redlink_definitions::{
    GameDefinitions, LumpName, LumpNameError, MapData, MapFormat, MapLinedef,
    MapNode, MapNodeChild, MapSector, MapSeg, MapSidedef, MapSubsector,
    MapThing, MapVertex, classic_switch_pairs, resolve_base_subsector_sector,
    switch_pair,
};
pub use sbardef::{
    GlyphSpacing, MinimapBackground, StatusBar, StatusBarAlign,
    StatusBarAlignment, StatusBarCondition, StatusBarCrop, StatusBarElement,
    StatusBarElementKind, StatusBarFont, StatusBarFrame, StatusBarNumber,
    StatusBarTest, StatusBarText, StatusBarWidget, StatusBars, WideSide,
};
pub use skydefs::{SkyDefinition, SkyDefinitions, SkyFire, SkyKind, SkyLayer};
pub use store::{
    MountId, Namespace, ResourceError, ResourceId, ResourceInfo, ResourceStore,
    WadKind,
};
pub use translations::{PaletteTranslation, PlayerBack};

#[cfg(test)]
mod tests;
