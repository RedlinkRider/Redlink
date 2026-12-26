//! Prepares render data from a loaded map, runtime level and WAD resources.
//!
//! ## Prepare a map scene
//!
//! Keep the CPU mesh and decoded artwork stages separate so callers can time,
//! cache, or reuse them independently. The caller supplies already loaded
//! map resources, the runtime level, texture catalogs, and palette data.
//!
//! ```
//! use redlink_engine::RuntimeLevel;
//! use redlink_render::mesh::MapScene;
//! use redlink_resources::{
//!     DecodedMap, FlatCatalog, Palette, PaletteSet, ResourceStore,
//!     WallTextureCatalog,
//! };
//! use redlink_scene::{
//!     ScenePreparationError, build_level_mesh, decode_level_assets,
//! };
//!
//! fn prepare(
//!     resources: &ResourceStore,
//!     map: &DecodedMap,
//!     level: &RuntimeLevel,
//!     textures: &WallTextureCatalog,
//!     flats: &FlatCatalog,
//!     palette: &Palette,
//!     palettes: &PaletteSet,
//! ) -> Result<(MapScene, redlink_render::SceneAssets), ScenePreparationError> {
//!     let mesh = build_level_mesh(resources, map, level, textures, flats)?;
//!     let assets = decode_level_assets(
//!         resources, &mesh, textures, flats, palette, palettes,
//!     )?;
//!     Ok((mesh, assets))
//! }
//! ```
//!
//! ## Scroll textures
//!
//! Once per frame, send how far the walls, floors and ceilings have scrolled.
//!
//! ```
//! use redlink_engine::SectorMovers;
//! use redlink_render::mesh::MapScene;
//! use redlink_render::{RenderError, Renderer};
//! use redlink_scene::texture_scrolls;
//!
//! fn scroll(
//!     scene: &MapScene,
//!     movers: &SectorMovers,
//!     scrolls: &mut Vec<[f64; 2]>,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<(), RenderError> {
//!     texture_scrolls(scene, movers, scrolls);
//!     renderer.set_texture_scrolls(scrolls)
//! }
//! ```
//!
//! ## Upload and synchronize world sprites
//!
//! Decode sprite placements once when loading a level, upload their indexed
//! images with the same `SceneAssets` used by wall materials, then synchronize
//! visible sprites with the current tic and interpolated frame state.
//!
//! ```
//! use redlink_engine::RuntimeLevel;
//! use redlink_render::{RenderError, Renderer, SceneAssets};
//! use redlink_resources::{Palette, ResourceStore};
//! use redlink_scene::{ThingFrame, WorldThingSprites};
//!
//! fn upload_sprites(
//!     resources: &ResourceStore,
//!     level: &RuntimeLevel,
//!     palette: &Palette,
//!     assets: &SceneAssets,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<WorldThingSprites, RenderError> {
//!     let mut sprites = WorldThingSprites::decode(resources, level, palette);
//!     sprites.upload(renderer, assets)?;
//!     Ok(sprites)
//! }
//!
//! fn draw_sprites(
//!     sprites: &mut WorldThingSprites,
//!     level: &RuntimeLevel,
//!     tics: u32,
//!     frame: ThingFrame<'_>,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<(), RenderError> {
//!     sprites.sync(level, tics, frame, renderer)
//! }
//! ```

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

mod prepare;
mod sprites;

pub use prepare::{
    ScenePreparationError, build_level_mesh, decode_level_assets,
    texture_scrolls,
};
pub use sprites::{ThingFrame, WorldThingSprites};
