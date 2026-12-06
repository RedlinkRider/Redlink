//! Rendering infrastructure for Redlink.

#![forbid(unsafe_code)]

use std::ops::ControlFlow;

pub use crate::adapter::{AdapterProbe, AdapterReport, probe_adapters};
use crate::image::{
    UploadedImage, create_bind_group_layout, create_pipeline,
    validate_image_data,
};
use crate::map::{MapRenderer, clear_color};
pub use crate::scene::mesh;
use crate::scene::{
    DepthTarget, ScenePipelines, UploadedScene, create_camera_layout,
    create_depth_target, create_material_layout, create_scene_pipelines,
};
pub use crate::scene::{
    SKY_CAP_FADE_ROWS, SKY_CAP_FADE_START, VERTICAL_FOV_DEGREES,
    classic_colormap_row, classic_sky_texel, sky_cap_weight, sky_texture_row,
};
use crate::screen::ScreenRenderer;
pub use crate::screen::{
    screen_ndc_position, screen_position, screen_space_size,
};
use crate::timing::{FramePasses, GpuTimer, TimedPass};
pub use crate::timing::{GpuTimings, PassTime};
use crate::visibility::{NO_SURFACE, VisibilityPass};
use crate::world::WorldSprites;

mod adapter;
mod backend {
    //! Backend-specific renderer capabilities.

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum RendererBackend {
        #[cfg(not(target_arch = "wasm32"))]
        Native,
        #[cfg(target_arch = "wasm32")]
        BrowserWebGpu,
        #[cfg(target_arch = "wasm32")]
        BrowserWebGl2,
    }

    impl RendererBackend {
        pub(super) fn from_wgpu(backend: wgpu::Backend) -> Self {
            #[cfg(target_arch = "wasm32")]
            {
                if backend == wgpu::Backend::Gl {
                    return Self::BrowserWebGl2;
                }
                Self::BrowserWebGpu
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = backend;
                Self::Native
            }
        }

        #[cfg(target_arch = "wasm32")]
        pub(super) const fn supports_visibility(self) -> bool {
            !matches!(self, Self::BrowserWebGl2)
        }

        #[cfg(not(target_arch = "wasm32"))]
        pub(super) const fn supports_visibility(self) -> bool {
            true
        }

        #[cfg(target_arch = "wasm32")]
        pub(super) const fn uses_uniform_scene_tables(self) -> bool {
            matches!(self, Self::BrowserWebGl2)
        }

        #[cfg(not(target_arch = "wasm32"))]
        pub(super) const fn uses_uniform_scene_tables(self) -> bool {
            false
        }

        pub(super) fn required_limits(self) -> wgpu::Limits {
            match self {
                #[cfg(target_arch = "wasm32")]
                Self::BrowserWebGl2 => webgl2::required_limits(),
                #[cfg(not(target_arch = "wasm32"))]
                Self::Native => wgpu::Limits::default(),
                #[cfg(target_arch = "wasm32")]
                Self::BrowserWebGpu => wgpu::Limits::default(),
            }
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
mod error;
mod image;
mod map;
mod scene;
mod screen;
mod timing;
mod upload;
mod visibility;
mod world;

pub use crate::error::RenderError;
pub use crate::upload::{
    HeightLimit, LIGHT_ROWS, MapGrid, MapLine, MapLineSet, MapView, MaskedEdge,
    PALETTE_SIZE, SceneBatch, SceneCluster, SceneColormap, SceneMaterial,
    SceneUpload, SceneVertex, ScreenFlash, ScreenImage, ScreenSprite,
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

/// Owns GPU state for one native presentation surface.
pub struct Renderer<'window> {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'window>,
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
}

impl<'window> Renderer<'window> {
    /// Initializes wgpu with an owning display handle and a window on that display.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(
        window: impl wgpu::WindowHandle + 'window,
        display: impl raw_window_handle::HasDisplayHandle
        + std::fmt::Debug
        + Send
        + Sync
        + 'static,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        // Linux GL needs the display connection at instance creation.
        let descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(display),
            );
        pollster::block_on(Self::new_async(window, descriptor, size))
    }

    /// Initializes a renderer against a browser WebGPU or WebGL2 canvas.
    #[cfg(target_arch = "wasm32")]
    pub async fn new_web(
        canvas: web_sys::HtmlCanvasElement,
        size: SurfaceSize,
        backend: BrowserBackend,
    ) -> Result<Self, RenderError> {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = match backend {
            BrowserBackend::WebGpu => wgpu::Backends::BROWSER_WEBGPU,
            BrowserBackend::WebGl2 => wgpu::Backends::GL,
        };
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))?;
        Self::new_from_instance(instance, surface, size, canvas).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn new_async(
        window: impl wgpu::WindowHandle + 'window,
        descriptor: wgpu::InstanceDescriptor,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(
            wgpu::SurfaceTarget::from_window_without_display(window),
        )?;
        Self::new_from_instance(instance, surface, size).await
    }

    #[cfg(target_arch = "wasm32")]
    async fn new_from_instance(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'window>,
        size: SurfaceSize,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<Self, RenderError> {
        Self::finish_initialization(instance, surface, size, canvas).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn new_from_instance(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'window>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        Self::finish_initialization(instance, surface, size).await
    }

    async fn finish_initialization(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'window>,
        size: SurfaceSize,
        #[cfg(target_arch = "wasm32")] canvas: web_sys::HtmlCanvasElement,
    ) -> Result<Self, RenderError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let backend =
            backend::RendererBackend::from_wgpu(adapter.get_info().backend);
        let required_limits = backend.required_limits();
        #[cfg(target_arch = "wasm32")]
        let required_limits =
            required_limits.using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Redlink GPU device"),
                // Timestamps are optional; timing is reported unsupported
                // without them.
                required_features: adapter.features()
                    & wgpu::Features::TIMESTAMP_QUERY,
                required_limits,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await?;

        let initial = SurfaceSize::new(size.width.max(1), size.height.max(1))
            .fit_device(device.limits().max_texture_dimension_2d);
        let configuration = surface
            .get_default_config(&adapter, initial.width, initial.height)
            .ok_or(RenderError::UnsupportedSurface)?;
        let DevicePipelines {
            image_bind_group_layout,
            image_pipeline,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            visibility,
            map,
            screen,
            world_sprites,
        } = DevicePipelines::new_for_backend(
            &device,
            configuration.format,
            backend,
        );
        let depth_target = create_depth_target(
            &device,
            configuration.width,
            configuration.height,
        );
        // GL timestamps were observed running backwards between passes
        // (Mesa, wgpu 30), so GL reports timing as unsupported rather than
        // misleading numbers.
        let timer =
            (device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
                && adapter.get_info().backend != wgpu::Backend::Gl)
                .then(|| GpuTimer::new(&device, &queue));
        let configured = size.is_renderable();
        if configured {
            surface.configure(&device, &configuration);
        }

        Ok(Self {
            instance,
            surface,
            #[cfg(target_arch = "wasm32")]
            canvas,
            adapter,
            device,
            queue,
            configuration,
            image_bind_group_layout,
            image_pipeline,
            image: None,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            scene: None,
            visibility,
            visibility_enabled: false,
            timer,
            map,
            map_view: None,
            screen,
            world_sprites,
            backend,
            depth_target,
            configured,
            screen_blocks: 10,
        })
    }

    /// Waits for the display's refresh between frames when `enabled`, the
    /// default; otherwise presents as fast as frames are drawn, as frame
    /// measurements need. Returns whether the surface can present that
    /// way: some offer only display-paced presentation, such as wgpu's GL
    /// backend outside Windows, and then keep waiting for the refresh.
    pub fn set_vsync(&mut self, enabled: bool) -> bool {
        self.configuration.present_mode = if enabled {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if self.configured {
            self.surface.configure(&self.device, &self.configuration);
        }
        enabled
            || presents_unpaced(
                &self.surface.get_capabilities(&self.adapter).present_modes,
            )
    }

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

    /// The adapter this renderer draws with.
    #[must_use]
    pub fn adapter(&self) -> AdapterReport {
        self.adapter.get_info().into()
    }

    /// Replaces a lost surface using another handle provider for the same window.
    pub fn recreate_surface(
        &mut self,
        window: impl wgpu::WindowHandle + 'window,
    ) -> Result<(), RenderError> {
        #[cfg(target_arch = "wasm32")]
        let _ = window;
        #[cfg(target_arch = "wasm32")]
        let surface = self
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(self.canvas.clone()))?;
        #[cfg(not(target_arch = "wasm32"))]
        let surface = self.instance.create_surface(
            wgpu::SurfaceTarget::from_window_without_display(window),
        )?;
        let mut configuration = surface
            .get_default_config(
                &self.adapter,
                self.configuration.width,
                self.configuration.height,
            )
            .ok_or(RenderError::UnsupportedSurface)?;
        configuration.present_mode = self.configuration.present_mode;
        if self.configured {
            surface.configure(&self.device, &configuration);
        }
        if configuration.format != self.configuration.format {
            self.image_pipeline = create_pipeline(
                &self.device,
                &self.image_bind_group_layout,
                configuration.format,
            );
            self.scene_pipeline = create_scene_pipelines(
                &self.device,
                &self.camera_layout,
                &self.material_layout,
                configuration.format,
                false,
                self.backend,
            );
            self.scene_surface_pipeline =
                self.backend.supports_visibility().then(|| {
                    create_scene_pipelines(
                        &self.device,
                        &self.camera_layout,
                        &self.material_layout,
                        configuration.format,
                        true,
                        self.backend,
                    )
                });
            self.map.set_surface_format(&self.device, configuration.format);
            self.screen.set_surface_format(&self.device, configuration.format);
            self.world_sprites.set_surface_format(
                &self.device,
                configuration.format,
                self.backend.supports_visibility(),
            );
        }
        self.surface = surface;
        self.configuration = configuration;
        self.depth_target = create_depth_target(
            &self.device,
            self.configuration.width,
            self.configuration.height,
        );
        self.configure_visibility();
        Ok(())
    }

    /// Uploads an indexed, textured scene with its initial plane heights
    /// and sector lights.
    pub fn set_scene(
        &mut self,
        scene: SceneUpload<'_>,
    ) -> Result<(), RenderError> {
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
        let (_, _, viewport_width, viewport_height) = self.scene_viewport();
        if let Some(scene) = &mut self.scene {
            scene.update_camera(
                &self.queue,
                position,
                forward,
                level_tics,
                viewport_width,
                viewport_height,
            )?;
        }
        self.world_sprites.update_camera(
            &self.queue,
            position,
            forward,
            viewport_width,
            viewport_height,
        )?;
        Ok(())
    }

    /// Sets Redlink's view-size step, clamped to 2..=12. Steps 11 and 12 fill
    /// the surface, with different HUD visibility.
    pub fn set_screen_blocks(&mut self, blocks: u8) {
        self.screen_blocks = blocks.clamp(2, 12);
    }

    /// Current view-size step.
    #[must_use]
    pub const fn screen_blocks(&self) -> u8 {
        self.screen_blocks
    }

    fn scene_viewport(&self) -> (u32, u32, u32, u32) {
        if self.screen_blocks >= 11 {
            return (0, 0, self.configuration.width, self.configuration.height);
        }
        let viewport_width =
            (self.configuration.width * u32::from(self.screen_blocks) / 10)
                .max(1);
        let scene_area_height = (self.configuration.height * 168 / 200).max(1);
        let viewport_height =
            (scene_area_height * u32::from(self.screen_blocks) / 10).max(1);
        let viewport_x = (self.configuration.width - viewport_width) / 2;
        let viewport_y = (scene_area_height - viewport_height) / 2;
        (viewport_x, viewport_y, viewport_width, viewport_height)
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
        self.screen.set_images(&self.device, &self.queue, images, palette)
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

    /// Replaces the palette-indexed world sprites and their lit palette.
    pub fn set_world_sprite_images(
        &mut self,
        images: &[WorldSpriteImage<'_>],
        colormap: &[u8],
        colormap_rows: u32,
    ) -> Result<(), RenderError> {
        self.world_sprites.set_images(
            &self.device,
            &self.queue,
            images,
            colormap,
            colormap_rows,
        )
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

    /// Reconfigures presentation for a new physical pixel size.
    pub fn resize(&mut self, size: SurfaceSize) {
        self.configured = size.is_renderable();
        if !self.configured {
            return;
        }

        let size =
            size.fit_device(self.device.limits().max_texture_dimension_2d);
        self.configuration.width = size.width;
        self.configuration.height = size.height;
        self.surface.configure(&self.device, &self.configuration);
        self.depth_target = create_depth_target(
            &self.device,
            self.configuration.width,
            self.configuration.height,
        );
        self.configure_visibility();
    }

    /// Dimensions of the configured render target in pixels.
    #[must_use]
    pub const fn surface_size(&self) -> SurfaceSize {
        SurfaceSize::new(self.configuration.width, self.configuration.height)
    }

    /// Maximum width or height of one 2D texture on the selected device.
    #[must_use]
    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// Clears and presents one frame when the surface is drawable.
    pub fn draw(
        &mut self,
        before_present: impl FnOnce(),
    ) -> Result<FrameStatus, RenderError> {
        if !self.configured {
            return Ok(FrameStatus::Suspended);
        }

        let (frame, reconfigure_after_present) = match self.acquire_frame()? {
            ControlFlow::Continue(frame) => frame,
            ControlFlow::Break(status) => return Ok(status),
        };
        let view =
            frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let format = self.configuration.format;
        let background = match &self.map_view {
            Some(map_view) => {
                self.map.set_view(
                    &self.queue,
                    map_view,
                    format,
                    self.configuration.width,
                    self.configuration.height,
                );
                clear_color(map_view.background, format)
            }
            None => wgpu::Color { r: 0.025, g: 0.035, b: 0.055, a: 1.0 },
        };
        let scene = self.scene.as_ref().filter(|_| self.map_view.is_none());
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink frame encoder"),
            },
        );
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.device);
            timer.begin_frame();
        }
        let timer = self.timer.as_ref();
        let scene_viewport = self.scene_viewport();
        let surface_ids = match scene {
            Some(_) => self.visibility.begin_frame(),
            None => None,
        };
        let wrote_ids = surface_ids.is_some();
        {
            let color = Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(background),
                    store: wgpu::StoreOp::Store,
                },
            });
            let with_ids = surface_ids.map(|ids| {
                [
                    color.clone(),
                    Some(wgpu::RenderPassColorAttachment {
                        view: ids,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: f64::from(NO_SURFACE),
                                g: 0.0,
                                b: 0.0,
                                a: 0.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ]
            });
            let color_attachments = match &with_ids {
                Some(attachments) => attachments.as_slice(),
                None => std::slice::from_ref(&color),
            };
            let depth_attachment =
                scene.map(|_| wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_target.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                });
            let mut pass =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Redlink clear pass"),
                    color_attachments,
                    depth_stencil_attachment: depth_attachment,
                    timestamp_writes: timer
                        .and_then(|timer| timer.render_writes(TimedPass::Main)),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            if self.map_view.is_some() {
                self.map.draw(&mut pass);
            } else if let Some(scene) = scene {
                let (viewport_x, viewport_y, viewport_width, viewport_height) =
                    scene_viewport;
                pass.set_viewport(
                    viewport_x as f32,
                    viewport_y as f32,
                    viewport_width as f32,
                    viewport_height as f32,
                    0.0,
                    1.0,
                );
                scene.draw(
                    &mut pass,
                    if with_ids.is_some() {
                        self.scene_surface_pipeline
                            .as_ref()
                            .unwrap_or(&self.scene_pipeline)
                    } else {
                        &self.scene_pipeline
                    },
                );
                self.world_sprites.draw(&mut pass, with_ids.is_some());
            } else if let Some(image) = &self.image {
                image.draw(
                    &mut pass,
                    &self.image_pipeline,
                    SurfaceSize::new(
                        self.configuration.width,
                        self.configuration.height,
                    ),
                );
            }
        }
        let screen_border = (self.map_view.is_none()
            && self.scene.is_some()
            && self.screen_blocks <= 10
            && (self.screen_blocks < 10
                || self.configuration.width as f32 * 240.0
                    / self.configuration.height.max(1) as f32
                    > 320.0))
            .then_some(scene_viewport);
        self.screen.record_pass(
            &self.queue,
            &mut encoder,
            &view,
            (self.configuration.width, self.configuration.height),
            screen_border,
            timer.and_then(|timer| timer.render_writes(TimedPass::Screen)),
        );
        let passes = FramePasses {
            wrote_ids,
            visibility: self
                .visibility
                .record(&mut encoder, timer.and_then(GpuTimer::compute_writes)),
            screen: self.screen.has_draw_work(),
        };
        if let Some(timer) = &mut self.timer {
            timer.resolve(&mut encoder, passes);
        }
        self.queue.submit([encoder.finish()]);
        self.visibility.end_frame();
        if let Some(timer) = &mut self.timer {
            timer.end_frame();
        }
        before_present();
        self.queue.present(frame);
        if reconfigure_after_present {
            self.surface.configure(&self.device, &self.configuration);
            Ok(FrameStatus::Reconfigured)
        } else {
            Ok(FrameStatus::Presented)
        }
    }

    /// Acquires the surface texture to draw into, with whether the surface
    /// must be reconfigured once it is presented, or the status to report
    /// without drawing.
    fn acquire_frame(
        &mut self,
    ) -> Result<
        ControlFlow<FrameStatus, (wgpu::SurfaceTexture, bool)>,
        RenderError,
    > {
        Ok(match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => {
                ControlFlow::Continue((frame, false))
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                ControlFlow::Continue((frame, true))
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.configuration);
                ControlFlow::Break(FrameStatus::Reconfigured)
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                ControlFlow::Break(FrameStatus::Lost)
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded => {
                ControlFlow::Break(FrameStatus::Unavailable)
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::SurfaceValidation);
            }
        })
    }
}

/// Whether a surface offering `modes` can present without waiting for the
/// display refresh, as `PresentMode::AutoNoVsync` then selects.
fn presents_unpaced(modes: &[wgpu::PresentMode]) -> bool {
    modes.iter().any(|mode| {
        matches!(
            mode,
            wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox
        )
    })
}

#[cfg(test)]
mod tests;
