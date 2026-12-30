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
//! ## Show deep water
//!
//! Sectors with Boom's deep water look different from below and above their
//! surface. Once per frame, find out where the camera is, and complete the
//! tables of plane heights and sector lights before you send them. The first
//! upload needs complete tables, too.
//!
//! ```
//! use redlink_engine::{RuntimeLevel, RuntimeSectorId};
//! use redlink_render::mesh::{MapScene, WaterView};
//! use redlink_render::{CameraPose, RenderError, Renderer};
//! use redlink_scene::{lighting_sector, water_view};
//!
//! fn send_tables(
//!     scene: &MapScene,
//!     level: &RuntimeLevel,
//!     camera: &CameraPose,
//!     heights: &mut Vec<f32>,
//!     lights: &mut Vec<i32>,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<WaterView, RenderError> {
//!     let view = water_view(scene, level, camera, heights);
//!     scene.add_deep_water(view, heights, lights);
//!     renderer.set_plane_heights(heights)?;
//!     renderer.set_sector_lights(lights)?;
//!     Ok(view)
//! }
//!
//! /// The light on what stands in `sector`, such as the player's weapon.
//! fn light(level: &RuntimeLevel, sector: RuntimeSectorId, view: WaterView) -> Option<i32> {
//!     let lit_by = lighting_sector(level, sector, view);
//!     level.light_on_bodies(lit_by, |id| Some(level.sector(id)?.light_level))
//! }
//! ```
//!
//! The water may also color the whole view, as red for lava. Decode its
//! colormaps with the level, and choose the palette for the camera.
//!
//! ```
//! use redlink_engine::RuntimeLevel;
//! use redlink_render::mesh::WaterView;
//! use redlink_render::{CameraPose, RenderError, Renderer, ViewPalette};
//! use redlink_resources::{
//!     DecodedMap, Palette, PaletteSet, ResourceError, ResourceStore,
//! };
//! use redlink_scene::WaterColormaps;
//!
//! fn decode(
//!     resources: &ResourceStore,
//!     map: &DecodedMap,
//!     level: &RuntimeLevel,
//!     palette: &Palette,
//!     palettes: &PaletteSet,
//! ) -> Result<WaterColormaps, ResourceError> {
//!     WaterColormaps::decode(resources, map, level, palette, palettes)
//! }
//!
//! /// `normal` are the palettes of the scene's assets, `flash` the index of one.
//! fn color_view(
//!     colormaps: &WaterColormaps,
//!     normal: &[ViewPalette],
//!     flash: usize,
//!     level: &RuntimeLevel,
//!     camera: &CameraPose,
//!     view: WaterView,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<(), RenderError> {
//!     let colormap = colormaps.at(level, camera, view);
//!     let water = colormap.and_then(|colormap| colormaps.palettes(colormap)?.get(flash));
//!     let Some(normal) = normal.get(flash) else { return Ok(()) };
//!     // The sectors with a colormap of their own keep it.
//!     let palette = water.map(|water| water.with_sector_colormaps(normal));
//!     let palette = palette.as_ref().unwrap_or(normal);
//!     renderer.set_palette(&palette.plain, &palette.lit)
//! }
//! ```
//!
//! ## Color sectors
//!
//! ID24's lines give sectors a colormap of their own. Decode them with the
//! level, before the upload, because they add rows to the colormap of the
//! assets. Then complete the lights of each frame after the deep water, and
//! pass them to the sprites with [`ThingFrame::sector_colormaps`].
//!
//! ```
//! use redlink_engine::RuntimeLevel;
//! use redlink_render::SceneAssets;
//! use redlink_render::mesh::MapScene;
//! use redlink_resources::{
//!     DecodedMap, Palette, PaletteSet, ResourceError, ResourceStore,
//! };
//! use redlink_scene::SectorColormaps;
//!
//! fn decode(
//!     resources: &ResourceStore,
//!     map: &DecodedMap,
//!     level: &RuntimeLevel,
//!     palette: &Palette,
//!     palettes: &PaletteSet,
//!     assets: &mut SceneAssets,
//! ) -> Result<SectorColormaps, ResourceError> {
//!     SectorColormaps::decode(resources, map, level, palette, palettes, assets)
//! }
//!
//! fn complete_lights(
//!     scene: &MapScene,
//!     level: &RuntimeLevel,
//!     colormaps: &SectorColormaps,
//!     lights: &mut [i32],
//! ) {
//!     scene.set_sector_colormaps(colormaps.first_rows(level), lights);
//! }
//! ```
//!
//! ## Scroll textures
//!
//! Once per frame, send how far the walls, floors and ceilings have scrolled.
//!
//! ```
//! use redlink_engine::SectorMovers;
//! use redlink_render::mesh::{MapScene, TextureShift, WaterView};
//! use redlink_render::{RenderError, Renderer};
//! use redlink_scene::texture_scrolls;
//!
//! fn scroll(
//!     scene: &MapScene,
//!     movers: &SectorMovers,
//!     view: WaterView,
//!     scrolls: &mut Vec<TextureShift>,
//!     renderer: &mut Renderer<'_>,
//! ) -> Result<(), RenderError> {
//!     texture_scrolls(scene, movers, view, scrolls);
//!     renderer.set_texture_scrolls(scrolls)
//! }
//! ```
//!
//! ## Let skies burn
//!
//! A WAD can set skies on fire. Light them before the upload, and let them
//! burn in every frame.
//!
//! ```
//! use redlink_render::mesh::MapScene;
//! use redlink_render::{RenderError, Renderer, SceneAssets};
//! use redlink_resources::ResourceStore;
//! use redlink_scene::SkyFires;
//!
//! fn light(resources: &ResourceStore, scene: &MapScene, assets: &mut SceneAssets) -> SkyFires {
//!     SkyFires::light(resources.sky_definitions(), &scene.materials, assets)
//! }
//!
//! fn frame(fires: &mut SkyFires, tics: u32, renderer: &mut Renderer<'_>) -> Result<(), RenderError> {
//!     fires.burn(tics, renderer)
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

mod deep_water;
mod prepare;
mod sector_colormaps;
mod sky_fires;
mod sprites;
mod water_colormaps;

pub use deep_water::{lighting_sector, water_view};
pub use prepare::{
    ScenePreparationError, build_level_mesh, decode_level_assets,
    texture_scrolls,
};
pub use sector_colormaps::SectorColormaps;
pub use sky_fires::SkyFires;
pub use sprites::{ThingFrame, WorldThingSprites};
pub use water_colormaps::WaterColormaps;
