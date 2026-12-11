//! Rendering infrastructure for Redlink.

#![forbid(unsafe_code)]

pub use crate::adapter::{AdapterProbe, AdapterReport, probe_adapters};
pub use crate::camera::CameraPose;
pub use crate::image::GAMMA_LEVELS;
use crate::image::{
    UploadedImage, create_bind_group_layout, create_pipeline,
    validate_image_data,
};
use crate::map::MapRenderer;
pub use crate::scene::mesh;
pub use crate::scene::{
    CullingStats, GpuCullingMode, OcclusionSample, SKY_CAP_FADE_ROWS,
    classic_colormap_row, classic_sky_texel, sky_cap_weight, sky_texture_row,
};
use crate::scene::{
    DepthTarget, GpuCullingPipeline, HierarchicalDepth,
    HierarchicalDepthPipeline, ScenePipelines, UploadedScene,
    create_camera_layout, create_depth_target, create_material_layout,
    create_scene_pipelines,
};
use crate::screen::ScreenRenderer;
pub use crate::screen::{
    screen_ndc_position, screen_position, screen_space_size,
};
use crate::timing::GpuTimer;
pub use crate::timing::{GpuTimings, PassTime};
use crate::visibility::VisibilityPass;
use crate::world::WorldSprites;

mod adapter;
mod backend {
    //! Backend-specific renderer capabilities.

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) struct RendererBackend {
        pub(super) wgpu_backend: wgpu::Backend,
    }

    impl RendererBackend {
        pub(super) const fn from_wgpu(backend: wgpu::Backend) -> Self {
            Self { wgpu_backend: backend }
        }

        #[cfg(target_arch = "wasm32")]
        pub(super) const fn supports_visibility(self) -> bool {
            !matches!(self.wgpu_backend, wgpu::Backend::Gl)
        }

        #[cfg(not(target_arch = "wasm32"))]
        pub(super) const fn supports_visibility(self) -> bool {
            true
        }

        #[cfg(target_arch = "wasm32")]
        pub(super) const fn uses_uniform_scene_tables(self) -> bool {
            matches!(self.wgpu_backend, wgpu::Backend::Gl)
        }

        #[cfg(not(target_arch = "wasm32"))]
        pub(super) const fn uses_uniform_scene_tables(self) -> bool {
            false
        }

        pub(super) fn required_limits(self) -> wgpu::Limits {
            #[cfg(target_arch = "wasm32")]
            if self.wgpu_backend == wgpu::Backend::Gl {
                return webgl2::required_limits();
            }
            wgpu::Limits::default()
        }

        pub(super) fn scene_shader(self) -> std::borrow::Cow<'static, str> {
            if self.uses_uniform_scene_tables() {
                return webgl2::scene_shader();
            }
            crate::scene::native_scene_shader()
        }
    }

    #[path = "../backend/webgl2.rs"]
    pub(super) mod webgl2;
}
mod camera;
mod error;
mod frame;
mod fuzz;
mod image;
mod map;
mod scene;
mod scene_assets;
mod screen;
mod surface;
mod timing;
mod upload;
mod visibility;
mod wipe;
mod world;

pub use crate::error::RenderError;
pub use crate::frame::Screenshot;
pub use crate::scene_assets::{
    MaterialTexels, SceneAssets, SceneSources, ViewPalette, lit_palette,
    plain_palette,
};

/// Native graphics backend selection for a new renderer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RendererSelection {
    /// Honor `WGPU_BACKEND` and wgpu's automatic backend choice.
    #[default]
    Auto,
    /// Vulkan.
    Vulkan,
    /// OpenGL or OpenGL ES.
    Gl,
    /// Direct3D 12.
    Dx12,
    /// Metal.
    Metal,
}

impl RendererSelection {
    fn backends(self) -> Option<wgpu::Backends> {
        match self {
            Self::Auto => None,
            Self::Vulkan => Some(wgpu::Backends::VULKAN),
            Self::Gl => Some(wgpu::Backends::GL),
            Self::Dx12 => Some(wgpu::Backends::DX12),
            Self::Metal => Some(wgpu::Backends::METAL),
        }
    }
}

pub use crate::upload::{
    HeightLimit, LIGHT_ROWS, MapGrid, MapLine, MapLineSet, MapView, MaskedEdge,
    PALETTE_SIZE, SceneBatch, SceneCluster, SceneColormap, SceneMaterial,
    SceneUpload, SceneVertex, ScreenFlash, ScreenImage, ScreenShade,
    ScreenSprite, SurfaceKind, TextureAnchor, WorldSprite, WorldSpriteImage,
};

/// Physical dimensions of a presentation surface in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceSize {
    /// Surface width in physical pixels.
    pub width: u32,
    /// Surface height in physical pixels.
    pub height: u32,
}

/// Graphics API to try for one browser renderer initialization.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub enum BrowserBackend {
    /// The browser's WebGPU implementation.
    WebGpu,
    /// WebGL2 through wgpu's GL backend.
    WebGl2,
}

impl SurfaceSize {
    /// Creates physical surface dimensions.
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
    hierarchical_depth: Option<HierarchicalDepthPipeline>,
    visibility: VisibilityPass,
    map: MapRenderer,
    screen: ScreenRenderer,
    world_sprites: WorldSprites,
}

impl DevicePipelines {
    fn new_for_backend(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        backend: backend::RendererBackend,
    ) -> Self {
        let image_bind_group_layout = create_bind_group_layout(device);
        let image_pipeline =
            create_pipeline(device, &image_bind_group_layout, format);
        let camera_layout = create_camera_layout(device, backend);
        let material_layout = create_material_layout(device);
        let scene_pipeline = create_scene_pipelines(
            device,
            &camera_layout,
            &material_layout,
            format,
            false,
            backend,
        );
        let scene_surface_pipeline = backend.supports_visibility().then(|| {
            create_scene_pipelines(
                device,
                &camera_layout,
                &material_layout,
                format,
                true,
                backend,
            )
        });
        Self {
            image_bind_group_layout,
            image_pipeline,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            gpu_culling: backend
                .supports_visibility()
                .then(|| GpuCullingPipeline::new(device)),
            hierarchical_depth: backend
                .supports_visibility()
                .then(|| HierarchicalDepthPipeline::new(device)),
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

/// Owns GPU state for one native presentation surface, or for drawing
/// without one.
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
    /// Present only on devices that can cull on the GPU.
    gpu_culling: Option<GpuCullingPipeline>,
    gpu_culling_mode: GpuCullingMode,
    hierarchical_depth_pipeline: Option<HierarchicalDepthPipeline>,
    /// Present while culling by occlusion.
    hierarchical_depth: Option<HierarchicalDepth>,
    depth_generation: u64,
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
    backend: backend::RendererBackend,
    depth_target: DepthTarget,
    configured: bool,
    /// View size: 2..=10 reserves a border and status area, 11 shows a mini
    /// HUD over a full view, and 12 hides the HUD.
    screen_blocks: u8,
    field_of_view_degrees: f32,
    light: ViewLight,
    /// The copy of the scene fuzz samples, when the surface can be copied.
    scene_copy: Option<fuzz::SceneCopy>,
    /// Gamma correction level, below [`GAMMA_LEVELS`].
    gamma: u8,
    wipe: wipe::Wipe,
}

/// Light the whole view is drawn in besides each sector's light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewLight {
    /// Light steps added to every sector light. Source: `extralight`.
    pub extra_light: i32,
    /// A colormap row every surface and world sprite takes whatever its
    /// light, as invulnerability and light amplification give. Source:
    /// `fixedcolormap`.
    pub fixed_colormap: Option<u32>,
    /// Whether the sky takes the fixed colormap too; the original draws it
    /// unchanged.
    pub fixed_sky: bool,
}

/// Horizontal field of view of a full-surface 4:3 view. Wider surfaces show
/// more to the sides and narrower ones less above and below.
pub const DEFAULT_FIELD_OF_VIEW_DEGREES: f32 = 90.0;
/// Narrowest and widest selectable field of view, in degrees at 4:3.
pub const FIELD_OF_VIEW_RANGE_DEGREES: (f32, f32) = (60.0, 120.0);

impl<'window> Renderer<'window> {
    /// Frames so far that recorded visible surfaces for a readback.
    #[must_use]
    pub const fn visibility_samples(&self) -> u64 {
        self.visibility.samples()
    }

    /// Times each pass on the GPU while `enabled`. Returns whether the
    /// device supports timing.
    pub fn set_gpu_timing(&mut self, enabled: bool) -> bool {
        if let Some(timer) = &mut self.timer {
            timer.set_enabled(enabled);
        }
        self.timer.is_some()
    }

    /// GPU time per pass since the last call, or `None` when the device
    /// supports no timing. Results lag the frames they describe.
    pub fn take_gpu_timings(&mut self) -> Option<GpuTimings> {
        self.timer.as_mut().map(GpuTimer::take)
    }

    /// Scene culling work since the last call; empty without a scene.
    pub fn take_culling_stats(&mut self) -> CullingStats {
        self.scene
            .as_mut()
            .map(UploadedScene::take_culling_stats)
            .unwrap_or_default()
    }

    /// Asks to measure, on the next frame that can, how many frustum-visible
    /// scene clusters the finished depth buffer hides. A diagnostic: the
    /// measuring frame draws those clusters a second time.
    pub fn request_occlusion_sample(&mut self) {
        if let Some(scene) = &mut self.scene {
            scene.request_occlusion_sample(&self.device);
        }
    }

    /// The latest completed occlusion sample, without blocking.
    pub fn take_occlusion_sample(&mut self) -> Option<OcclusionSample> {
        self.scene.as_mut()?.collect_occlusion_sample(&self.device)
    }

    /// Culls scene clusters as `mode` asks, as far as the device supports.
    /// Returns the mode in effect.
    pub fn set_gpu_culling(&mut self, mode: GpuCullingMode) -> GpuCullingMode {
        let indirect = self.gpu_culling.is_some()
            && self
                .adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION);
        let counts = self
            .device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
        self.gpu_culling_mode = match mode {
            _ if !indirect => GpuCullingMode::Off,
            GpuCullingMode::Occlusion if !counts => GpuCullingMode::Frustum,
            mode => mode,
        };
        self.configure_depth();
        self.configure_gpu_culling();
        self.gpu_culling_mode
    }

    fn configure_gpu_culling(&mut self) {
        if let Some(scene) = &mut self.scene {
            scene.set_gpu_culling(
                &self.device,
                self.gpu_culling
                    .as_ref()
                    .filter(|_| self.gpu_culling_mode != GpuCullingMode::Off),
                self.gpu_culling_mode == GpuCullingMode::Occlusion,
            );
        }
    }

    /// Creates the depth target for the configured size, with its hierarchical depth
    /// while culling by occlusion.
    fn configure_depth(&mut self) {
        let occlusion = self.gpu_culling_mode == GpuCullingMode::Occlusion;
        self.depth_target = create_depth_target(
            &self.device,
            self.configuration.width,
            self.configuration.height,
            occlusion,
        );
        self.hierarchical_depth = self
            .hierarchical_depth_pipeline
            .as_ref()
            .filter(|_| occlusion)
            .map(|pipeline| {
                self.depth_generation += 1;
                HierarchicalDepth::new(
                    &self.device,
                    pipeline,
                    &self.depth_target,
                    self.depth_generation,
                )
            });
    }

    /// The adapter this renderer draws with.
    #[must_use]
    pub fn adapter(&self) -> AdapterReport {
        self.adapter.get_info().into()
    }

    /// Uploads an indexed, textured scene with its initial plane heights
    /// and sector lights.
    pub fn set_scene(
        &mut self,
        scene: SceneUpload<'_>,
    ) -> Result<(), RenderError> {
        let colormap =
            image::gamma_corrected(scene.colormap.pixels, self.gamma);
        let scene = SceneUpload {
            colormap: SceneColormap { pixels: &colormap, ..scene.colormap },
            ..scene
        };
        let scene = UploadedScene::new(
            &self.device,
            &self.queue,
            &self.camera_layout,
            &self.material_layout,
            scene,
            self.backend,
        )?;
        self.scene = Some(scene);
        self.image = None;
        self.configure_visibility();
        self.configure_gpu_culling();
        Ok(())
    }

    /// Releases the active map scene and its render data immediately.
    pub fn clear_scene(&mut self) {
        self.scene = None;
        self.image = None;
        self.map_view = None;
        self.map.clear();
        self.world_sprites.clear();
        self.configure_visibility();
    }

    /// Enables or disables visible-surface sampling. While enabled, a
    /// frame that draws the scene after [`Self::request_visible_surfaces`]
    /// reports the surface IDs it shows through
    /// [`Self::take_visible_surfaces`].
    pub fn set_surface_visibility(&mut self, enabled: bool) {
        self.visibility_enabled = enabled;
        self.configure_visibility();
    }

    /// Samples the visible surfaces of the next scene frame that can; with
    /// a readback still in flight the request waits for it. Callers pace
    /// requests, since each sample costs GPU time.
    pub const fn request_visible_surfaces(&mut self) {
        self.visibility.request();
    }

    /// Copies the newest completed visible-surface bitset into `out`
    /// without blocking: bit `id % 32` of word `id / 32` is set for each
    /// visible surface ID. Returns `false` when no new result is ready;
    /// results lag the frames they describe.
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
    /// length uploaded with the scene.
    pub fn set_plane_heights(
        &mut self,
        plane_heights: &[f32],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_plane_heights(&self.queue, plane_heights)?;
        }
        Ok(())
    }

    /// Selects the uploaded material each batch is drawn with, by batch
    /// index, so animated and switched textures need no geometry upload.
    /// The table must have one entry per uploaded batch.
    pub fn set_batch_materials(
        &mut self,
        batch_materials: &[usize],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_batch_materials(batch_materials)?;
        }
        Ok(())
    }

    /// Replaces the active scene's sector light levels. The table must
    /// have the length uploaded with the scene.
    pub fn set_sector_lights(
        &mut self,
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &mut self.scene {
            scene.update_sector_lights(&self.queue, sector_lights)?;
        }
        Ok(())
    }

    /// Updates the active scene's camera and wall scroll clock.
    pub fn set_camera(
        &mut self,
        position: [f32; 3],
        forward: [f32; 3],
        level_tics: u32,
    ) -> Result<(), RenderError> {
        let tangents = self.scene_view_tangents();
        if let Some(scene) = &mut self.scene {
            scene.update_camera(
                &self.queue,
                position,
                forward,
                level_tics,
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

    /// Sets the view's extra light and fixed colormap from the next
    /// [`Self::set_camera`].
    pub const fn set_view_light(&mut self, light: ViewLight) {
        self.light = light;
    }

    /// Sets Redlink's view-size step, clamped to 2..=12. Steps 11 and 12 fill
    /// the surface, with different HUD visibility.
    pub fn set_screen_blocks(&mut self, blocks: u8) {
        self.screen_blocks = blocks.clamp(2, 12);
    }

    /// Sets the horizontal field of view of a 4:3 view in degrees, clamped to
    /// [`FIELD_OF_VIEW_RANGE_DEGREES`].
    pub fn set_field_of_view_degrees(&mut self, degrees: f32) {
        let (narrowest, widest) = FIELD_OF_VIEW_RANGE_DEGREES;
        if degrees.is_finite() {
            self.field_of_view_degrees = degrees.clamp(narrowest, widest);
        }
    }

    /// Current view-size step.
    #[must_use]
    pub const fn screen_blocks(&self) -> u8 {
        self.screen_blocks
    }

    /// Tangents of the scene's horizontal and vertical half view angles.
    #[must_use]
    pub fn scene_view_tangents(&self) -> [f32; 2] {
        let (_, _, width, height) = self.scene_viewport();
        scene_view_tangents(
            SurfaceSize::new(
                self.configuration.width,
                self.configuration.height,
            ),
            self.screen_blocks,
            self.field_of_view_degrees,
            width,
            height,
        )
    }

    fn scene_viewport(&self) -> (u32, u32, u32, u32) {
        if self.screen_blocks >= 11 {
            return (0, 0, self.configuration.width, self.configuration.height);
        }
        let viewport_width =
            (self.configuration.width * u32::from(self.screen_blocks) / 10)
                .max(1);
        let scene_area_height = self.map_area().3;
        let viewport_height =
            (scene_area_height * u32::from(self.screen_blocks) / 10).max(1);
        let viewport_x = (self.configuration.width - viewport_width) / 2;
        let viewport_y = (scene_area_height - viewport_height) / 2;
        (viewport_x, viewport_y, viewport_width, viewport_height)
    }

    /// The screen above the status bar, which the map fills.
    fn map_area(&self) -> (u32, u32, u32, u32) {
        let height = (self.configuration.height * 168 / 200).max(1);
        (0, 0, self.configuration.width, height)
    }

    /// Replaces one set of map lines.
    pub fn set_map_lines(
        &mut self,
        set: MapLineSet,
        lines: &[MapLine],
    ) -> Result<(), RenderError> {
        self.map.set_lines(&self.device, &self.queue, set, lines)
    }

    /// Shows the map with `view` instead of the scene, or the scene again
    /// when `view` is `None`.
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

    /// Replaces every screen image and the 256-colour RGBA8 palette they
    /// are drawn with, packing the images into one atlas. Placed sprites
    /// are cleared.
    pub fn set_screen_images(
        &mut self,
        images: &[ScreenImage<'_>],
        palette: &[u8],
    ) -> Result<(), RenderError> {
        let palette = image::gamma_corrected(palette, self.gamma);
        self.screen.set_images(&self.device, &self.queue, images, &palette)
    }

    /// Replaces the images placed in viewport logical space, drawn over the
    /// scene or map in order.
    pub fn set_screen_sprites(
        &mut self,
        sprites: &[ScreenSprite],
    ) -> Result<(), RenderError> {
        self.screen.set_sprites(&self.device, &self.queue, sprites)
    }

    /// Sets the palette-indexed flat tiled around reduced scene viewports.
    pub fn set_screen_border_fill(
        &mut self,
        image: Option<u32>,
    ) -> Result<(), RenderError> {
        self.screen.set_border_fill(image)
    }

    /// Sets a blended colour wash drawn before the screen sprites.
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
    pub fn set_palette(
        &mut self,
        plain: &[u8],
        lit: &[u8],
    ) -> Result<(), RenderError> {
        let plain = image::gamma_corrected(plain, self.gamma);
        let map_palette = bytemuck::try_from_bytes::<[[u8; 4]; 256]>(&plain)
            .map_err(|_| RenderError::InvalidScreenPalette)?;
        let lit = image::gamma_corrected(lit, self.gamma);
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
    pub fn set_world_sprite_images(
        &mut self,
        images: &[WorldSpriteImage<'_>],
        colormap: &[u8],
        colormap_rows: u32,
    ) -> Result<(), RenderError> {
        let colormap = image::gamma_corrected(colormap, self.gamma);
        self.world_sprites.set_images(
            &self.device,
            &self.queue,
            images,
            &colormap,
            colormap_rows,
        )
    }

    /// Sets the gamma correction level, below [`GAMMA_LEVELS`], for the
    /// palettes uploaded from now on; send the view palette again with
    /// [`Self::set_palette`] to brighten what is drawn already.
    pub fn set_gamma(&mut self, level: u8) {
        self.gamma = level.min(GAMMA_LEVELS - 1);
    }

    /// The gamma correction level.
    #[must_use]
    pub const fn gamma(&self) -> u8 {
        self.gamma
    }

    /// Replaces the static map-thing placements rendered as world sprites.
    pub fn set_world_sprites(
        &mut self,
        sprites: &[WorldSprite],
    ) -> Result<(), RenderError> {
        self.world_sprites.set_sprites(&self.device, &self.queue, sprites)
    }

    /// Uploads one RGBA8 image for aspect-preserving presentation.
    pub fn set_image_rgba(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), RenderError> {
        validate_image_data(width, height, pixels.len())?;
        let maximum = self.device.limits().max_texture_dimension_2d;
        if width > maximum || height > maximum {
            return Err(RenderError::ImageExceedsDeviceLimit {
                width,
                height,
                maximum,
            });
        }

        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Redlink presented image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Redlink presented image sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let bind_group =
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink presented image bindings"),
                layout: &self.image_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
        self.image = Some(UploadedImage {
            _texture: texture,
            bind_group,
            width,
            height,
        });
        Ok(())
    }
}

/// Tangents of the half view angles in world units. A reduced view keeps the
/// full-surface view's scale and shows its middle, so the status bar and
/// border crop the scene instead of shrinking it.
fn scene_view_tangents(
    surface: SurfaceSize,
    screen_blocks: u8,
    field_of_view_degrees: f32,
    width: u32,
    height: u32,
) -> [f32; 2] {
    let surface_width = surface.width.max(1) as f32;
    let surface_height = surface.height.max(1) as f32;
    let full_height = if screen_blocks >= 11 {
        surface_height
    } else {
        surface_height * f32::from(screen_blocks) / 10.0
    };
    let aspect = (surface_width / surface_height).min(4.0 / 3.0);
    let horizontal_4_3 = (field_of_view_degrees.to_radians() * 0.5).tan();
    let vertical =
        horizontal_4_3 / aspect * height.max(1) as f32 / full_height.max(1.0);
    [
        vertical * width.max(1) as f32 / height.max(1) as f32,
        vertical / scene::PIXEL_STRETCH,
    ]
}

#[cfg(test)]
mod tests;
