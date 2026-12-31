//! GPU rendering and screenshot readback for Redlink.
//!
//! Build scene geometry and decode its resources with [`mesh::build_map_scene`]
//! and [`SceneAssets::decode`], then upload both to a [`Renderer`].
//!
//! Convert Doom map coordinates into renderer coordinates with [`CameraPose`].
//!
//! ```
//! use redlink_render::CameraPose;
//! let camera = CameraPose::from_map(128.0, 64.0, 41.0, 0.0, 0.0)?;
//! assert_eq!(camera.position, [128.0, 41.0, -64.0]);
//! assert_eq!(camera.forward, [1.0, 0.0, 0.0]);
//! # Ok::<(), redlink_render::RenderError>(())
//! ```
//!
//! A headless renderer needs a GPU adapter. This example uses a GPU and
//! reads the rendered frame synchronously. Supply a prepared mesh, its assets,
//! plane heights and light levels in map order.
//!
//! ```no_run
//! use redlink_render::{Renderer, RendererSelection, SurfaceSize};
//! # #[cfg(not(target_arch = "wasm32"))]
//! # fn render(mesh: &redlink_render::mesh::MapScene, assets: &redlink_render::SceneAssets,
//! #           heights: &[f32], lights: &[i32]) -> Result<(), redlink_render::RenderError> {
//! let mut renderer = Renderer::new_headless(
//!     SurfaceSize::new(1280, 720),
//!     RendererSelection::Auto,
//! )?;
//! renderer.upload_map_scene(mesh, assets, heights, lights)?;
//! let pose = redlink_render::CameraPose::from_map(0.0, 0.0, 41.0, 0.0, 0.1)?;
//! renderer.set_camera_pose(pose, 0)?;
//! let image = renderer.screenshot()?;
//! assert_eq!(image.width, 1280);
//! # Ok(())
//! # }
//! ```
//!
//! Screen images use palette-index and coverage byte pairs. Replace images
//! and their palette together, then place an image in viewport logical units.
//!
//! ```no_run
//! use redlink_render::{Renderer, ScreenImage, ScreenShade, ScreenSprite};
//! # fn screen(renderer: &mut Renderer<'_>, palette: &[u8]) -> Result<(), redlink_render::RenderError> {
//! let pixels = [12_u8, 255];
//! renderer.set_screen_images(
//!     &[ScreenImage { width: 1, height: 1, texels: &pixels, colors: None, drawn_size: None }],
//!     palette,
//! )?;
//! renderer.set_screen_sprites(&[ScreenSprite {
//!     image: 0,
//!     position: [0.0, 0.0],
//!     scale: [1.0, 1.0],
//!     shade: ScreenShade::Plain,
//!     framed: false,
//!     part: None,
//! }])?;
//! // The same image tiled around a reduced view.
//! renderer.set_screen_border_fill(Some(0))?;
//! # Ok(())
//! # }
//! ```
//!
//! [`Renderer::screenshot`] waits for GPU readback and returns row-major RGBA8.
//! Invalid screen palette data returns [`RenderError::InvalidScreenPalette`]. A
//! renderer without a drawable frame returns [`RenderError::NothingToCapture`].
//! Use `?` to preserve the concrete error for the calling application.

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

pub use crate::adapter::{AdapterProbe, AdapterReport, probe_adapters};
#[cfg(target_arch = "wasm32")]
pub use crate::backend::BrowserBackend;
use crate::backend::RendererBackend;
pub use crate::backend::RendererSelection;
pub use crate::blend_order::BlendOrder;
pub use crate::camera::CameraPose;
pub use crate::color_blind::ColorBlindFilter;
pub use crate::image::GAMMA_LEVELS;
use crate::image::{UploadedImage, create_bind_group_layout, create_pipeline};
use crate::map::MapRenderer;
pub use crate::scene::mesh;
pub use crate::scene::{
    CullingStats, OcclusionSample, SKY_CAP_FADE_ROWS, classic_colormap_row,
    classic_sky_texel, defined_sky_texel, dynamic_sky_offset, sky_cap_weight,
    sky_texture_row, stretched_sky_fade_rows, stretched_sky_row,
    transferred_sky_texel,
};
use crate::scene::{
    DepthTarget, GpuCullingPipeline, ScenePipelines, UploadedScene,
    create_camera_layout, create_depth_target, create_material_layout,
    create_scene_pipelines,
};
use crate::screen::ScreenRenderer;
pub use crate::screen::{
    screen_ndc_position, screen_position, screen_space_size,
};
use crate::timing::GpuTimer;
pub use crate::timing::{GpuTimings, PassTime};
use crate::tint::Tints;
pub use crate::view::{
    DEFAULT_FIELD_OF_VIEW_DEGREES, FIELD_OF_VIEW_RANGE_DEGREES, ViewLight,
};
use crate::visibility::VisibilityPass;
use crate::world::WorldSprites;

mod adapter;
mod backend;
mod blend_order;
mod camera;
mod color_blind;
mod error;
mod frame;
mod fuzz;
mod gpu;
mod hall_of_mirrors;
mod image;
mod map;
mod scene;
mod scene_assets;
mod screen;
mod surface;
mod timing;
mod tint;
mod upload;
mod view;
mod visibility;
mod wipe;
mod world;

pub use crate::error::RenderError;
pub use crate::frame::Screenshot;
pub use crate::scene_assets::{
    MaterialSky, MaterialTexels, SceneAssets, SceneSources, ViewPalette,
    lit_palette, plain_palette,
};

pub use crate::upload::{
    HeightLimit, LIGHT_ROWS, MapGrid, MapLine, MapLineSet, MapView, MaskedEdge,
    MaterialLayer, PALETTE_SIZE, SceneBatch, SceneCluster, SceneColormap,
    SceneMaterial, SceneUpload, SceneVertex, ScreenFlash, ScreenImage,
    ScreenShade, ScreenSprite, SkyFront, SkyProjection, SkySource, SmallMap,
    SurfaceKind, TextureAnchor, WorldSprite, WorldSpriteImage,
};

/// Physical dimensions of a presentation surface in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceSize {
    /// Surface width in physical pixels.
    pub width: u32,
    /// Surface height in physical pixels.
    pub height: u32,
}

impl SurfaceSize {
    /// Creates physical surface dimensions. See the [example](crate).
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    const fn is_renderable(self) -> bool {
        self.width > 0 && self.height > 0
    }

    fn fit_device(self, maximum: u32) -> Self {
        let longest = self.width.max(self.height);
        if !self.is_renderable() || longest <= maximum {
            return self;
        }
        let scale = |dimension| {
            let scaled =
                u64::from(dimension) * u64::from(maximum) / u64::from(longest);
            (scaled as u32).max(1)
        };
        Self::new(scale(self.width), scale(self.height))
    }
}

/// Result of attempting to present one frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameStatus {
    /// A cleared frame was submitted and presented.
    Presented,
    /// Presentation is suspended while the surface has no drawable area.
    Suspended,
    /// The surface was temporarily unavailable; a later frame may proceed.
    Unavailable,
    /// The surface changed and was reconfigured for a later frame.
    Reconfigured,
    /// The native surface was lost and must be recreated from its window.
    Lost,
}

/// Layouts, pipelines and passes that depend only on the device and the
/// output format. Every pipeline the renderer creates at start-up belongs
/// here, so the GPU smoke test builds exactly what the renderer builds.
struct DevicePipelines {
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_pipeline: wgpu::RenderPipeline,
    camera_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    scene_pipeline: ScenePipelines,
    scene_surface_pipeline: Option<ScenePipelines>,
    gpu_culling: Option<GpuCullingPipeline>,
    visibility: VisibilityPass,
    map: MapRenderer,
    screen: ScreenRenderer,
    world_sprites: WorldSprites,
}

impl DevicePipelines {
    fn new_for_backend(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        backend: RendererBackend,
    ) -> Self {
        let image_bind_group_layout = create_bind_group_layout(device);
        let image_pipeline =
            create_pipeline(device, &image_bind_group_layout, format);
        let camera_layout = create_camera_layout(device, backend);
        let material_layout = create_material_layout(device);
        let (scene_pipeline, scene_surface_pipeline) = create_scene_pipelines(
            device,
            &camera_layout,
            &material_layout,
            format,
            backend,
        );
        Self {
            image_bind_group_layout,
            image_pipeline,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            gpu_culling: GpuCullingPipeline::new(device),
            visibility: VisibilityPass::new(
                device,
                backend.supports_visibility(),
            ),
            map: MapRenderer::new(device, format),
            screen: ScreenRenderer::new(device, format),
            world_sprites: WorldSprites::new(
                device,
                format,
                backend.supports_visibility(),
            ),
        }
    }
}

/// Owns GPU state for one presentation surface, or for drawing without one.
///
/// ```no_run
/// use redlink_render::{FrameStatus, RenderError, Renderer, RendererSelection, SurfaceSize};
///
/// /// `window` is a shared window, such as winit's in an `Arc`.
/// fn open<W, D>(window: W, display: D, vulkan: bool) -> Result<Renderer<'static>, RenderError>
/// where
///     W: wgpu::WindowHandle + 'static,
///     D: raw_window_handle::HasDisplayHandle + std::fmt::Debug + Send + Sync + 'static,
/// {
///     let size = SurfaceSize::new(1280, 720);
///     let mut renderer = if vulkan {
///         Renderer::new_with_selection(window, display, size, RendererSelection::Vulkan)?
///     } else {
///         Renderer::new(window, display, size)?
///     };
///     println!("drawing with {:?}", renderer.adapter());
///     if !renderer.set_vsync(false) {
///         println!("the display still paces the frames");
///     }
///     Ok(renderer)
/// }
///
/// fn redraw<W>(renderer: &mut Renderer<'static>, window: W) -> Result<(), RenderError>
/// where
///     W: wgpu::WindowHandle + 'static,
/// {
///     match renderer.draw(|| {})? {
///         FrameStatus::Lost => renderer.recreate_surface(window),
///         // The others need nothing: a later frame draws again.
///         _ => Ok(()),
///     }
/// }
///
/// fn resized(renderer: &mut Renderer<'static>, width: u32, height: u32) {
///     renderer.resize(SurfaceSize::new(width, height));
///     // Smaller than the window when it exceeds the device's largest texture.
///     let SurfaceSize { width, height } = renderer.surface_size();
///     let largest = renderer.max_texture_dimension_2d();
///     println!("{width}x{height} of at most {largest}");
/// }
/// ```
pub struct Renderer<'window> {
    instance: wgpu::Instance,
    /// `None` for a renderer that only takes screenshots.
    surface: Option<wgpu::Surface<'window>>,
    #[cfg(target_arch = "wasm32")]
    canvas: web_sys::HtmlCanvasElement,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_pipeline: wgpu::RenderPipeline,
    image: Option<UploadedImage>,
    camera_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    scene_pipeline: ScenePipelines,
    /// The scene pipeline that also writes surface IDs.
    scene_surface_pipeline: Option<ScenePipelines>,
    scene: Option<UploadedScene>,
    /// Present on devices that can cull scene clusters.
    gpu_culling: Option<GpuCullingPipeline>,
    visibility: VisibilityPass,
    visibility_enabled: bool,
    /// Per-pass GPU timing, when the device supports timestamps.
    timer: Option<GpuTimer>,
    map: MapRenderer,
    /// When set, the map replaces the scene.
    map_view: Option<MapView>,
    /// Images in viewport logical space, drawn over the scene or map.
    screen: ScreenRenderer,
    world_sprites: WorldSprites,
    backend: RendererBackend,
    depth_target: DepthTarget,
    configured: bool,
    /// View size: 2..=10 reserves a border and status area, 11 shows the
    /// fullscreen HUD over a full view, 12 hides the HUD, and the larger ones
    /// show further status bars of a WAD.
    screen_blocks: u8,
    /// Rows of 200 below the view, if not those of Doom's status bar.
    status_bar_height: Option<u8>,
    field_of_view_degrees: f32,
    light: ViewLight,
    stretch_sky: bool,
    dynamic_sky: bool,
    /// The copy of the scene fuzz samples, when the surface can be copied.
    scene_copy: Option<fuzz::SceneCopy>,
    /// Gamma correction level, below [`GAMMA_LEVELS`].
    gamma: u8,
    color_blind_filter: ColorBlindFilter,
    wipe: wipe::Wipe,
    hall_of_mirrors: hall_of_mirrors::HallOfMirrors,
    transparent_background: bool,
}

impl std::fmt::Debug for Renderer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("width", &self.configuration.width)
            .field("height", &self.configuration.height)
            .field("headless", &self.surface.is_none())
            .field("has_scene", &self.scene.is_some())
            .finish_non_exhaustive()
    }
}

impl<'window> Renderer<'window> {
    /// Frames so far that recorded visible surfaces for a readback.
    /// See the [example](Self::take_visible_surfaces).
    #[must_use]
    pub const fn visibility_samples(&self) -> u64 {
        self.visibility.samples()
    }

    /// Times each pass on the GPU while `enabled`. Returns whether the device
    /// supports timing. See the [example](Self::take_visible_surfaces).
    pub fn set_gpu_timing(&mut self, enabled: bool) -> bool {
        if let Some(timer) = &mut self.timer {
            timer.set_enabled(enabled);
        }
        self.timer.is_some()
    }

    /// GPU time per pass since the last call, or `None` when the device
    /// supports no timing. Results lag the frames they describe.
    /// See the [example](Self::take_visible_surfaces).
    pub fn take_gpu_timings(&mut self) -> Option<GpuTimings> {
        self.timer.as_mut().map(GpuTimer::take)
    }

    /// Scene culling work since the last call; empty without a scene.
    /// See the [example](Self::take_visible_surfaces).
    pub fn take_culling_stats(&mut self) -> CullingStats {
        self.scene
            .as_mut()
            .map(UploadedScene::take_culling_stats)
            .unwrap_or_default()
    }

    /// Asks to measure, on the next frame that can, how many frustum-visible
    /// scene clusters the finished depth buffer hides. A diagnostic: the
    /// measuring frame draws those clusters a second time.
    /// See the [example](Self::take_visible_surfaces).
    pub fn request_occlusion_sample(&mut self) {
        if let Some(scene) = &mut self.scene {
            scene.request_occlusion_sample(&self.device);
        }
    }

    /// The latest completed occlusion sample, without blocking.
    /// See the [example](Self::take_visible_surfaces).
    pub fn take_occlusion_sample(&mut self) -> Option<OcclusionSample> {
        self.scene.as_mut()?.collect_occlusion_sample(&self.device)
    }

    /// Creates the depth target for the configured size.
    fn configure_depth(&mut self) {
        self.depth_target = create_depth_target(
            &self.device,
            self.configuration.width,
            self.configuration.height,
        );
    }

    /// The adapter this renderer draws with. See the [example](Self).
    #[must_use]
    pub fn adapter(&self) -> AdapterReport {
        self.adapter.get_info().into()
    }

    /// Uploads an indexed, textured scene with its initial plane heights
    /// and sector lights.
    ///
    /// # Errors
    ///
    /// Reports invalid scene geometry, references, materials or colormap
    /// data, or scene tables that exceed backend limits. The previous
    /// scene remains active if the upload returns an error.
    ///
    /// ```
    /// use redlink_render::{RenderError, Renderer, SceneUpload};
    ///
    /// // `Renderer::upload_map_scene` makes the upload of a map's scene.
    /// fn show(renderer: &mut Renderer<'_>, scene: SceneUpload<'_>) -> Result<(), RenderError> {
    ///     println!("{} triangles", scene.indices.len() / 3);
    ///     renderer.set_scene(scene)
    /// }
    /// ```
    pub fn set_scene(
        &mut self,
        scene: SceneUpload<'_>,
    ) -> Result<(), RenderError> {
        self.set_scene_with_steps(scene, &[])
    }

    fn set_scene_with_steps(
        &mut self,
        scene: SceneUpload<'_>,
        step_edges: &[(u32, [f32; 4])],
    ) -> Result<(), RenderError> {
        let true_colors = scene.materials.iter().any(|it| it.colors.is_some());
        let tints = self.tints(true_colors, scene.colormap.pixels);
        let colormap = self.displayed(scene.colormap.pixels);
        let scene = SceneUpload {
            colormap: SceneColormap { pixels: &colormap, ..scene.colormap },
            ..scene
        };
        let mut scene = UploadedScene::new(
            &self.device,
            &self.queue,
            [&self.camera_layout, &self.material_layout],
            scene,
            tints,
            self.backend,
            step_edges,
        )?;
        if let Some(pipeline) = &self.gpu_culling {
            scene.cull_on_gpu(&self.device, pipeline);
        }
        self.scene = Some(scene);
        self.hall_of_mirrors.forget();
        self.image = None;
        self.configure_visibility();
        Ok(())
    }

    /// Releases the active map scene and its render data immediately.
    /// See the [example](Self::upload_map_scene).
    pub fn clear_scene(&mut self) {
        self.scene = None;
        self.image = None;
        self.map_view = None;
        self.map.clear();
        self.world_sprites.clear();
        self.configure_visibility();
    }

    /// Enables or disables visible-surface sampling. While enabled, a frame
    /// that draws the scene after [`Self::request_visible_surfaces`] reports
    /// the surface IDs it shows through [`Self::take_visible_surfaces`].
    /// See the [example](Self::take_visible_surfaces).
    pub fn set_surface_visibility(&mut self, enabled: bool) {
        self.visibility_enabled = enabled;
        self.configure_visibility();
    }

    /// Samples the visible surfaces of the next scene frame that can; with a
    /// readback still in flight the request waits for it. Callers pace
    /// requests, since each sample costs GPU time.
    /// See the [example](Self::take_visible_surfaces).
    pub const fn request_visible_surfaces(&mut self) {
        self.visibility.request();
    }

    /// Copies the newest completed visible-surface bitset into `out`
    /// without blocking: bit `id % 32` of word `id / 32` is set for each
    /// visible surface ID. Returns `false` when no new result is ready;
    /// results lag the frames they describe. On success the new words
    /// replace the contents, reusing capacity. On `false`, `out` is unchanged.
    ///
    /// ```
    /// use redlink_render::Renderer;
    ///
    /// fn start(renderer: &mut Renderer<'_>) {
    ///     renderer.set_surface_visibility(true);
    ///     if !renderer.set_gpu_timing(true) {
    ///         println!("this device cannot time its work");
    ///     }
    /// }
    ///
    /// // Ask before drawing, and poll after it.
    /// fn ask(renderer: &mut Renderer<'_>) {
    ///     renderer.request_visible_surfaces();
    ///     renderer.request_occlusion_sample();
    /// }
    ///
    /// fn poll(renderer: &mut Renderer<'_>, last: &mut Vec<u32>) {
    ///     if renderer.take_visible_surfaces(last) {
    ///         let visible: u64 = last.iter().map(|word| u64::from(word.count_ones())).sum();
    ///         println!("{visible} visible surfaces");
    ///     }
    ///     if let Some(sample) = renderer.take_occlusion_sample() {
    ///         println!("Occlusion {sample:?}");
    ///     }
    ///     if let Some(time) = renderer.take_gpu_timings().and_then(|times| times.main.mean_ms()) {
    ///         println!("{time} ms for the scene on the GPU");
    ///     }
    ///     println!("Culling {:?}", renderer.take_culling_stats());
    ///     println!("{} surface samples so far", renderer.visibility_samples());
    /// }
    /// ```
    pub fn take_visible_surfaces(&mut self, out: &mut Vec<u32>) -> bool {
        self.visibility.collect(&self.device, out)
    }

    fn configure_visibility(&mut self) {
        let words = self
            .scene
            .as_ref()
            .filter(|_| self.visibility_enabled)
            .map(|scene| scene.surface_words);
        self.visibility.configure(
            &self.device,
            words,
            (self.configuration.width, self.configuration.height),
        );
    }

    /// Replaces the active scene's plane heights. The table must have the
    /// length uploaded with the scene. Without a scene this does nothing.
    /// See the [example](Self::upload_map_scene).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::PlaneHeightCount`] for another length, or
    /// [`RenderError::InvalidPlaneHeight`] for a height that is not finite.
    pub fn set_plane_heights(
        &mut self,
        plane_heights: &[f32],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_plane_heights(&self.queue, plane_heights)?;
        }
        Ok(())
    }

    /// Selects the uploaded material each batch is drawn with, by batch index,
    /// so animated and switched textures need no geometry upload. The table
    /// must have one entry per uploaded batch. Without a scene this does
    /// nothing. See the [example](Self::upload_map_scene).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BatchMaterialCount`] for another length, or
    /// [`RenderError::InvalidSceneBatch`] for an unknown material.
    pub fn set_batch_materials(
        &mut self,
        batch_materials: &[usize],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_batch_materials(batch_materials)?;
        }
        Ok(())
    }

    /// Replaces the active scene's sector light levels. The table must have the
    /// length uploaded with the scene. Without a scene this does nothing.
    /// See the [example](Self::upload_map_scene).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::SectorLightCount`] for another length.
    pub fn set_sector_lights(
        &mut self,
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_sector_lights(&self.queue, sector_lights)?;
        }
        Ok(())
    }

    /// Replaces how the textures of the active scene lie on their surfaces and
    /// how far they have scrolled, from [`mesh::MapScene::texture_scrolls`]. Without a
    /// scene this does nothing. See the [example](Self::upload_map_scene).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::TextureScrollCount`] for a table without exactly
    /// the scene's entries.
    pub fn set_texture_scrolls(
        &mut self,
        scrolls: &[mesh::TextureShift],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_texture_scrolls(&self.queue, scrolls)?;
        }
        Ok(())
    }

    /// Moves the skies that scroll by themselves, as a [`SkyLayer`] can, to
    /// where they are `level_seconds` into the level. Without a scene this
    /// does nothing.
    ///
    /// ```no_run
    /// # fn frame(renderer: &mut redlink_render::Renderer<'_>, tics: u32, between_tics: f64) {
    /// renderer.set_sky_time((f64::from(tics) + between_tics) / 35.0);
    /// # }
    /// ```
    ///
    /// [`SkyLayer`]: redlink_resources::SkyLayer
    pub fn set_sky_time(&mut self, level_seconds: f64) {
        if let Some(scene) = &mut self.scene {
            scene.scroll_skies(&self.queue, level_seconds);
        }
    }

    /// Replaces a picture of the material with index `material` by another of
    /// the same size, as for a sky on fire. The caps of a sky keep the colors
    /// and rows of the picture uploaded with the scene. Without a scene this
    /// does nothing.
    ///
    /// ```no_run
    /// use redlink_render::{MaterialLayer, RenderError, Renderer};
    ///
    /// /// `indices` are the palette indices of all texels, by row.
    /// fn show(renderer: &mut Renderer<'_>, sky: usize, indices: &[u8]) -> Result<(), RenderError> {
    ///     let texels: Vec<u8> = indices.iter().flat_map(|&index| [index, 255]).collect();
    ///     renderer.set_material_texels(sky, MaterialLayer::Texture, &texels)
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidSceneBatch`] for an unknown material, or
    /// [`RenderError::InvalidImageData`] for texels of another size.
    pub fn set_material_texels(
        &mut self,
        material: usize,
        layer: MaterialLayer,
        texels: &[u8],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &self.scene {
            scene.update_material(&self.queue, material, layer, texels)?;
        }
        Ok(())
    }

    /// Updates the active scene from a [`CameraPose`] and elapsed level tics.
    /// See the [headless example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidCamera`] for unusable camera vectors
    /// when a scene is active.
    pub fn set_camera_pose(
        &mut self,
        pose: CameraPose,
        level_tics: u32,
    ) -> Result<(), RenderError> {
        self.set_camera(pose.position, pose.forward, level_tics)
    }

    /// Updates the active scene's camera and the clock of the fuzz. Both vectors
    /// use renderer coordinates. For map coordinates, convert with
    /// [`CameraPose::from_map`] and use [`Self::set_camera_pose`].
    /// See the [example](Self::set_screen_blocks).
    ///
    /// # Errors
    ///
    /// An active scene rejects non-finite vectors and a zero direction.
    pub fn set_camera(
        &mut self,
        position: [f32; 3],
        forward: [f32; 3],
        level_tics: u32,
    ) -> Result<(), RenderError> {
        let tangents = self.scene_view_tangents();
        if let Some(scene) = &mut self.scene {
            scene.sky_mode = if self.stretch_sky {
                scene::SkyMode::Stretched
            } else if self.dynamic_sky {
                scene::SkyMode::Dynamic
            } else {
                scene::SkyMode::Classic
            };
            scene.update_camera(
                &self.queue,
                position,
                forward,
                self.light,
                tangents,
            )?;
        }
        if let Some(copy) = &mut self.scene_copy {
            copy.set_level_tics(level_tics);
        }
        self.world_sprites.update_camera(
            &self.queue,
            position,
            forward,
            self.light.extra_light,
            self.light.fixed_colormap,
            tangents,
        )?;
        Ok(())
    }

    /// Stretches the whole sky to the height of a level view, from the next
    /// [`Self::set_camera`]. Off until set.
    /// See the [example](Self::set_screen_blocks).
    pub const fn set_stretch_sky(&mut self, enabled: bool) {
        self.stretch_sky = enabled;
    }

    /// Places the bottom 128 rows of a taller sky where a classic sky lies, as
    /// Helion's Dynamic sky mode does (see [`dynamic_sky_offset`]), from the
    /// next [`Self::set_camera`]. Off until set; a stretched sky overrides it.
    /// See the [example](Self::set_screen_blocks).
    pub const fn set_dynamic_sky(&mut self, enabled: bool) {
        self.dynamic_sky = enabled;
    }

    /// Lets the pixels no surface of the world covers keep what the frames
    /// before left there, as the original does, instead of the background
    /// colour. Off until set; a transparent background overrides it.
    /// See the [example](Self::set_screen_blocks).
    pub fn set_hall_of_mirrors(&mut self, enabled: bool) {
        self.hall_of_mirrors.set_enabled(enabled);
    }

    /// Leaves the pixels no surface of the world covers transparent in
    /// [`Self::screenshot`], instead of opaque in the background colour.
    /// See the [example](Self::set_screen_blocks).
    pub fn set_transparent_background(&mut self, enabled: bool) {
        self.transparent_background = enabled;
    }

    /// Replaces one set of map lines. See the [example](Self::set_map_view).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidMapLine`] for an end that is not finite,
    /// or [`RenderError::TooManyMapLines`]. The previous lines then remain.
    pub fn set_map_lines(
        &mut self,
        set: MapLineSet,
        lines: &[MapLine],
    ) -> Result<(), RenderError> {
        self.map.set_lines(&self.device, &self.queue, set, lines)
    }

    /// Shows the map with `view` instead of the scene, or the scene again
    /// when `view` is `None`.
    ///
    /// ```
    /// use redlink_render::{MapLine, MapLineSet, MapView, Renderer, RenderError};
    ///
    /// fn show_map(renderer: &mut Renderer<'_>, walls: &[MapLine]) -> Result<(), RenderError> {
    ///     renderer.set_map_lines(MapLineSet::Level, walls)?;
    ///     renderer.set_map_view(Some(MapView {
    ///         center: [0.0, 0.0], scale: 1.0 / 1024.0, line_width: 1.0 / 720.0,
    ///         background_index: 0, grid: None,
    ///     }))
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Non-finite view values or nonpositive grid spacing return
    /// [`RenderError::InvalidMapView`] before replacing the current view.
    pub fn set_map_view(
        &mut self,
        view: Option<MapView>,
    ) -> Result<(), RenderError> {
        if let Some(view) = &view
            && !(view.center.iter().all(|value| value.is_finite())
                && view.scale.is_finite()
                && view.line_width.is_finite()
                && view.grid.is_none_or(|grid| {
                    grid.origin.iter().all(|value| value.is_finite())
                        && grid.spacing.is_finite()
                        && grid.spacing > 0.0
                }))
        {
            return Err(RenderError::InvalidMapView);
        }
        self.map_view = view;
        Ok(())
    }

    /// Changes what sprites with [`ScreenShade::SmallMap`] show of the lines
    /// from [`Self::set_map_lines`]; nothing with `None`.
    ///
    /// ```
    /// use redlink_render::{Renderer, RenderError, ScreenShade, ScreenSprite, SmallMap};
    ///
    /// fn show_small_map(renderer: &mut Renderer<'_>, player: [f32; 2]) -> Result<(), RenderError> {
    ///     renderer.set_small_map(Some(SmallMap {
    ///         center: player, units_across: 1024.0, line_width: 1.0 / 400.0, darkness: 0.5,
    ///     }))?;
    ///     renderer.set_screen_sprites(&[ScreenSprite {
    ///         image: 0, position: [8.0, 8.0], scale: [72.0, 60.0],
    ///         shade: ScreenShade::SmallMap, framed: false, part: None,
    ///     }])
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Values that are not finite, or a width of 0 or less, return
    /// [`RenderError::InvalidMapView`] before replacing the current one.
    pub fn set_small_map(
        &mut self,
        small: Option<SmallMap>,
    ) -> Result<(), RenderError> {
        if let Some(small) = &small {
            let SmallMap { center: [x, y], units_across, .. } = *small;
            let values = [x, y, units_across, small.line_width, small.darkness];
            if !values.iter().all(|it| it.is_finite()) || units_across <= 0.0 {
                return Err(RenderError::InvalidMapView);
            }
        }
        self.map.small = small;
        Ok(())
    }

    /// Replaces every screen image and the 256-colour RGBA8 palette they are
    /// drawn with, packing the images into one atlas. Placed sprites are
    /// cleared. See the [example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidScreenPalette`],
    /// [`RenderError::InvalidScreenImage`] or
    /// [`RenderError::ScreenAtlasTooLarge`].
    pub fn set_screen_images(
        &mut self,
        images: &[ScreenImage<'_>],
        palette: &[u8],
    ) -> Result<(), RenderError> {
        let true_colors = images.iter().any(|image| image.colors.is_some());
        let tints = self.tints(true_colors, palette);
        let palette = self.displayed(palette);
        self.screen.set_images(
            &self.device,
            &self.queue,
            images,
            &palette,
            tints,
        )
    }

    /// Replaces the images placed in viewport logical space, drawn over the
    /// scene or map in order. See the [example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidScreenSprite`] for an image or colormap
    /// row that was not uploaded, and for a position or scale that cannot be
    /// drawn. The previous sprites then remain.
    pub fn set_screen_sprites(
        &mut self,
        sprites: &[ScreenSprite],
    ) -> Result<(), RenderError> {
        self.screen.set_sprites(&self.device, &self.queue, sprites)
    }

    /// Sets the palette-indexed flat tiled around reduced scene viewports.
    /// See the [example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidScreenSprite`] for an image that was not
    /// uploaded. The previous fill then remains.
    pub fn set_screen_border_fill(
        &mut self,
        image: Option<u32>,
    ) -> Result<(), RenderError> {
        self.screen.set_border_fill(image)
    }

    /// Sets a blended colour wash drawn before the screen sprites.
    /// See the [example](Self::set_palette).
    ///
    /// # Errors
    ///
    /// Non-finite or out-of-range color components or strength return
    /// [`RenderError::InvalidScreenFlash`] without changing the flash.
    pub fn set_screen_flash(
        &mut self,
        flash: ScreenFlash,
    ) -> Result<(), RenderError> {
        self.screen.set_flash(&self.queue, flash)
    }

    /// Switches the view to another PLAYPAL palette, as for the red pain
    /// and gold pickup flashes, without re-uploading images. `plain` is the
    /// palette's 256 RGBA8 colours and `lit` its colours under every
    /// colormap row, sized as uploaded with the scene and screen images.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidScreenPalette`] if the plain palette
    /// does not contain 256 colors or the sizes do not match an active
    /// upload. A later upload can fail after an earlier palette has changed.
    ///
    /// ```no_run
    /// use redlink_render::{RenderError, Renderer, ScreenFlash, ViewPalette};
    ///
    /// fn show_flash(renderer: &mut Renderer<'_>, palette: &ViewPalette) -> Result<(), RenderError> {
    ///     renderer.set_palette(&palette.plain, &palette.lit)?;
    ///     renderer.set_screen_flash(ScreenFlash {
    ///         color: [1.0, 0.0, 0.0],
    ///         strength: 0.45,
    ///     })?;
    ///     Ok(())
    /// }
    ///
    /// fn clear_flash(renderer: &mut Renderer<'_>) -> Result<(), RenderError> {
    ///     renderer.set_screen_flash(ScreenFlash::default())
    /// }
    /// ```
    pub fn set_palette(
        &mut self,
        plain: &[u8],
        lit: &[u8],
    ) -> Result<(), RenderError> {
        if let Some(tints) = self.screen.tints() {
            let filter = self.color_blind_filter;
            let rows = [plain, lit].concat();
            tints.set_palette(&self.queue, &rows, filter, self.gamma);
        }
        let plain = self.displayed(plain).into_owned();
        let map_palette = bytemuck::try_from_bytes::<[[u8; 4]; 256]>(&plain)
            .map_err(|_| RenderError::InvalidScreenPalette)?;
        let scene_tints =
            self.scene.as_ref().and_then(|scene| scene.tints.as_ref());
        for tints in scene_tints.into_iter().chain(self.world_sprites.tints()) {
            let filter = self.color_blind_filter;
            tints.set_palette(&self.queue, lit, filter, self.gamma);
        }
        let lit = self.displayed(lit);
        let lit = lit.as_ref();
        if let Some(scene) = &self.scene {
            scene.set_palette(&self.queue, lit)?;
        }
        self.world_sprites.set_palette(&self.queue, lit)?;
        let mut screen = Vec::with_capacity(plain.len() + lit.len());
        screen.extend_from_slice(&plain);
        screen.extend_from_slice(lit);
        self.screen.set_palette(&self.queue, &screen)?;
        self.map.set_palette(&self.queue, map_palette);
        Ok(())
    }

    /// Replaces the palette-indexed world sprites and their lit palette.
    /// Placed sprites are cleared.
    ///
    /// ```no_run
    /// use redlink_render::{RenderError, Renderer, SceneAssets, WorldSprite, WorldSpriteImage};
    ///
    /// fn place(renderer: &mut Renderer<'_>, assets: &SceneAssets) -> Result<(), RenderError> {
    ///     // One texel, hanging from its place on the floor: index and coverage.
    ///     let image = WorldSpriteImage {
    ///         width: 1, height: 1, offset: [0, 1], texels: &[112, 255],
    ///         colors: None, drawn_size: None,
    ///     };
    ///     renderer.set_world_sprite_images(&[image], &assets.colormap, assets.colormap_rows)?;
    ///     renderer.set_world_sprites(&[WorldSprite {
    ///         image: 0,
    ///         position: [128.0, 0.0, -64.0],
    ///         floor_height: 0.0,
    ///         light_level: 160,
    ///         colormap: 0,
    ///         fuzz: false,
    ///         translucency: None,
    ///     }])
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidWorldSpriteImage`] for a malformed image
    /// or a lit palette with fewer than 32 rows, or
    /// [`RenderError::WorldSpriteAtlasTooLarge`]. The previous images and
    /// sprites then remain.
    pub fn set_world_sprite_images(
        &mut self,
        images: &[WorldSpriteImage<'_>],
        colormap: &[u8],
        colormap_rows: u32,
    ) -> Result<(), RenderError> {
        let true_colors = images.iter().any(|image| image.colors.is_some());
        let tints = self.tints(true_colors, colormap);
        let colormap = self.displayed(colormap);
        self.world_sprites.set_images(
            &self.device,
            &self.queue,
            images,
            &colormap,
            colormap_rows,
            tints,
        )
    }

    /// Sets the gamma correction level, below [`GAMMA_LEVELS`], for the
    /// palettes uploaded from now on; send the view palette again with
    /// [`Self::set_palette`] to brighten what is drawn already.
    /// See the [example](Self::set_screen_blocks).
    pub fn set_gamma(&mut self, level: u8) {
        self.gamma = level.min(GAMMA_LEVELS - 1);
    }

    /// The gamma correction level. See the [example](Self::set_screen_blocks).
    #[must_use]
    pub const fn gamma(&self) -> u8 {
        self.gamma
    }

    /// Filters the colours of the palettes uploaded from now on, like
    /// [`Self::set_gamma`]. Returns whether this changes the filter.
    /// See the [example](Self::set_screen_blocks).
    pub fn set_color_blind_filter(&mut self, filter: ColorBlindFilter) -> bool {
        std::mem::replace(&mut self.color_blind_filter, filter) != filter
    }

    /// Light on true colors, where there are any, for the rows of `lit`.
    fn tints(&self, needed: bool, lit: &[u8]) -> Option<Tints> {
        let filter = self.color_blind_filter;
        needed.then(|| {
            Tints::new(&self.device, &self.queue, lit, filter, self.gamma)
        })
    }

    /// Palette colours as they are shown: filtered, then gamma corrected.
    fn displayed<'a>(&self, colors: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
        displayed_colors(colors, self.color_blind_filter, self.gamma)
    }

    /// Replaces the placements rendered as world sprites.
    /// See the [example](Self::set_world_sprite_images).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidWorldSprite`] for an image that was not
    /// uploaded or a placement that is not finite. The previous sprites then
    /// remain.
    pub fn set_world_sprites(
        &mut self,
        sprites: &[WorldSprite],
    ) -> Result<(), RenderError> {
        self.world_sprites.set_sprites(&self.device, &self.queue, sprites)
    }

    /// Uploads one RGBA8 image for aspect-preserving presentation. The next
    /// scene upload removes it.
    ///
    /// ```no_run
    /// use redlink_render::{RenderError, Renderer};
    ///
    /// fn show_gray(renderer: &mut Renderer<'_>) -> Result<(), RenderError> {
    ///     renderer.set_image_rgba(1, 1, &[128, 128, 128, 255])?;
    ///     renderer.draw(|| {})?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::EmptyImage`], [`RenderError::InvalidImageData`],
    /// [`RenderError::ImageTooLarge`] or
    /// [`RenderError::ImageExceedsDeviceLimit`]. The previous image then
    /// remains.
    pub fn set_image_rgba(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), RenderError> {
        self.image = Some(UploadedImage::new(
            &self.device,
            &self.queue,
            &self.image_bind_group_layout,
            width,
            height,
            pixels,
        )?);
        Ok(())
    }
}

fn displayed_colors(
    colors: &[u8],
    filter: ColorBlindFilter,
    gamma: u8,
) -> std::borrow::Cow<'_, [u8]> {
    if filter == ColorBlindFilter::Off {
        return image::gamma_corrected(colors, gamma);
    }
    image::gamma_corrected(&filter.apply(colors), gamma).into_owned().into()
}

#[cfg(test)]
mod tests;
