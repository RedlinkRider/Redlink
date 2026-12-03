//! Rendering infrastructure for Redlink.

#![deny(unsafe_code)]

use thiserror::Error;

pub use crate::adapter::{AdapterProbe, AdapterReport, probe_adapters};
use crate::image::{
    UploadedImage, aspect_fit_viewport, create_bind_group_layout,
    create_pipeline, validate_image_data,
};
use crate::map::{MapRenderer, clear_color};
use crate::scene::{
    DepthTarget, UploadedScene, create_camera_layout, create_depth_target,
    create_material_layout, create_scene_pipeline,
};
pub use crate::scene::{
    SKY_CAP_FADE_ROWS, SKY_CAP_FADE_START, classic_colormap_row,
    classic_sky_texel, sky_cap_weight,
};
use crate::screen::ScreenRenderer;
pub use crate::screen::virtual_screen_position;
use crate::surface_target::{DisplayConnection, create_surface};
use crate::timing::{FramePasses, GpuTimer, TimedPass};
pub use crate::timing::{GpuTimings, PassTime};
use crate::visibility::{NO_SURFACE, VisibilityPass};

mod adapter;
mod image;
mod map;
mod scene;
mod screen;
mod surface_target;
mod timing;
mod visibility;

pub use crate::surface_target::NativeSurfaceTarget;

/// Physical dimensions of a presentation surface in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceSize {
    /// Surface width in physical pixels.
    pub width: u32,
    /// Surface height in physical pixels.
    pub height: u32,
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

/// Renderer-facing textured scene vertex.
///
/// The horizontal position is fixed. The live height is read from the
/// scene's plane-height table, so moving sectors need no vertex re-upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// World-space position; `position[1]` is ignored at draw time.
    pub position: [f32; 3],
    /// Repeating normalized texture coordinates; `uv[1]` is used only
    /// without a [`TextureAnchor`].
    pub uv: [f32; 2],
    /// Plane-height table index giving the vertex height.
    pub height_plane: u32,
    /// Bound applied to the vertex height.
    pub height_limit: HeightLimit,
    /// Live vertical texture-coordinate pegging, if any.
    pub texture_anchor: Option<TextureAnchor>,
    /// Edge of a masked middle texture. When set, it decides the height and
    /// vertical texture coordinate; `height_plane`, `height_limit` and
    /// `texture_anchor` are ignored.
    pub masked: Option<MaskedEdge>,
    /// Sector-light table index shading the vertex.
    pub light_sector: u32,
    /// Classic light falloff of the surface.
    pub surface: SurfaceKind,
    /// Opaque ID reported by visible-surface sampling. The renderer does not
    /// interpret it; `u32::MAX` is reserved.
    pub surface_id: Option<u32>,
}

/// Which classic light falloff a surface uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceKind {
    Wall,
    /// A wall one light step darker (classic walls along the map X axis).
    DarkWall,
    /// A wall one light step brighter (classic walls along the map Y axis).
    BrightWall,
    /// A floor or ceiling.
    Plane,
    /// Sky backdrop: sampled by view direction at full brightness. The
    /// texture coordinates and light sector of such a vertex are unused.
    Sky,
}

/// Bound applied to a vertex height from another plane-height entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightLimit {
    None,
    AtMost(u32),
    AtLeast(u32),
}

/// Edge of a texture hung once, without tiling, in the opening between two
/// sectors: from the higher floor to the lower ceiling.
///
/// The texture's top is `top_offset` above the lower ceiling, or above the
/// higher floor when `on_floor` is set. The edge is the texture's top, or
/// its bottom one texture height below, clamped into the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskedEdge {
    /// Plane-height table indices of the two sectors' floors; each
    /// ceiling is the next entry.
    pub floors: [u32; 2],
    /// Whether the texture is placed from the higher floor.
    pub on_floor: bool,
    /// Map units from the placing plane up to the texture's top.
    pub top_offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
    /// Whether this is the texture's bottom edge.
    pub bottom: bool,
}

/// Vertical texture coordinate `(height[plane] + offset - y) / texture_height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureAnchor {
    /// Plane-height table index.
    pub plane: u32,
    /// Map-unit offset added to the anchor plane height.
    pub offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
}

/// Palette-indexed texture supplied during scene upload.
#[derive(Clone, Copy, Debug)]
pub struct SceneMaterial<'a> {
    /// Texture width in pixels.
    pub width: u32,
    /// Texture height in pixels.
    pub height: u32,
    /// Two bytes per texel, row-major: the palette index, then coverage
    /// (0 is transparent, 255 opaque).
    pub texels: &'a [u8],
}

/// Number of palette entries, and so the width of a [`SceneColormap`].
pub const PALETTE_SIZE: u32 = 256;
/// Light rows classic shading selects from; a colormap needs at least these.
pub const LIGHT_ROWS: u32 = 32;

/// Lit palette: the colour of every palette index under every colormap.
#[derive(Clone, Copy, Debug)]
pub struct SceneColormap<'a> {
    /// Number of rows; row 0 is the brightest light level.
    pub rows: u32,
    /// Row-major RGBA8, [`PALETTE_SIZE`] texels per row.
    pub pixels: &'a [u8],
}

/// Borrowed CPU scene data for one upload.
#[derive(Clone, Copy, Debug)]
pub struct SceneUpload<'a> {
    pub vertices: &'a [SceneVertex],
    pub indices: &'a [u32],
    pub materials: &'a [SceneMaterial<'a>],
    pub batches: &'a [SceneBatch],
    /// `[floor, ceiling]` height of every sector, in sector order.
    pub plane_heights: &'a [f32],
    /// Light level of every sector, in sector order.
    pub sector_lights: &'a [i32],
    pub colormap: SceneColormap<'a>,
}

/// Contiguous index range rendered with one material.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneBatch {
    /// Material index.
    pub material: usize,
    /// First index in the scene index buffer.
    pub first_index: u32,
    /// Number of indices to draw.
    pub index_count: u32,
}

/// Failure while initializing or driving the GPU presentation surface.
/// One automap line in map coordinates with an sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLine {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub color: [u8; 4],
}

/// Independently uploaded groups of map lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapLineSet {
    /// Level lines; upload only when their classification changes.
    Level,
    /// Small, frequently changing lines such as the player arrow.
    Markers,
}

/// A paletted image drawn on the classic 320x200 virtual screen.
#[derive(Clone, Copy, Debug)]
pub struct ScreenImage<'a> {
    pub width: u32,
    pub height: u32,
    /// Two bytes per texel, row-major: the palette index, then coverage
    /// (below 128 is transparent).
    pub texels: &'a [u8],
}

/// One uploaded [`ScreenImage`] placed on the virtual screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSprite {
    /// Index into the images passed to [`Renderer::set_screen_images`].
    pub image: u32,
    /// Top-left corner in virtual pixels; may lie off screen.
    pub position: [f32; 2],
}

/// How the map is viewed. Lengths are in frame heights, so the view does not
/// depend on the output resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    /// Map point at the frame centre.
    pub center: [f32; 2],
    /// Frame heights per map unit.
    pub scale: f32,
    /// Line thickness in frame heights; at least one pixel is drawn.
    pub line_width: f32,
    /// sRGB background colour.
    pub background: [u8; 4],
    /// A square grid drawn beneath the lines, when set.
    pub grid: Option<MapGrid>,
}

/// A square map grid with lines as thick as map lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapGrid {
    /// A map point that grid lines pass through.
    pub origin: [f32; 2],
    /// Distance between grid lines in map units.
    pub spacing: f32,
    /// sRGB colour.
    pub color: [u8; 4],
}

#[derive(Debug, Error)]
pub enum RenderError {
    /// The platform window did not provide usable native handles.
    #[error("could not obtain native window handles: {0}")]
    WindowHandle(#[from] raw_window_handle::HandleError),
    /// The native window could not be connected to wgpu.
    #[error("could not create the GPU presentation surface: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    /// No graphics adapter can present to the selected surface.
    #[error(
        "could not find a graphics adapter for the presentation surface: {0}"
    )]
    RequestAdapter(#[from] wgpu::RequestAdapterError),
    /// The graphics adapter could not create a logical device.
    #[error("could not create the GPU device: {0}")]
    RequestDevice(#[from] wgpu::RequestDeviceError),
    /// The adapter and surface have no mutually supported configuration.
    #[error("the graphics adapter does not support the presentation surface")]
    UnsupportedSurface,
    /// wgpu rejected presentation because renderer state is invalid.
    #[error("wgpu rejected the presentation surface state")]
    SurfaceValidation,
    /// An uploaded image has a zero width or height.
    #[error("render images must have non-zero dimensions")]
    EmptyImage,
    /// RGBA data does not contain exactly four bytes for every pixel.
    #[error(
        "image data has {actual} bytes; {expected} required for {width}×{height} pixels"
    )]
    InvalidImageData {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
        /// Required byte length.
        expected: usize,
        /// Supplied byte length.
        actual: usize,
    },
    /// Image dimensions overflow the addressable RGBA byte length.
    #[error("RGBA image dimensions {width}×{height} are too large")]
    ImageTooLarge {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
    },
    /// Image dimensions exceed the GPU's two-dimensional texture limit.
    #[error(
        "RGBA image dimensions {width}×{height} exceed the GPU limit of {maximum} pixels per side"
    )]
    ImageExceedsDeviceLimit {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
        /// Maximum supported width or height.
        maximum: u32,
    },
    /// A scene has no drawable triangles.
    #[error("scene must contain vertices and triangle indices")]
    EmptyScene,
    /// A scene index does not reference an uploaded vertex.
    #[error("scene index {index} references only {vertices} vertices")]
    InvalidSceneIndex { index: u32, vertices: usize },
    /// Camera vectors contain non-finite values or no usable direction.
    #[error("camera position and direction must be finite and non-zero")]
    InvalidCamera,
    /// The scene contains more indices than the GPU draw API can address.
    #[error("scene has too many indices")]
    TooManySceneIndices,
    /// A material batch has an invalid range or material index.
    #[error("scene contains an invalid material batch")]
    InvalidSceneBatch,
    /// A vertex references a plane-height entry the table does not have.
    #[error("scene vertex references plane height {plane} of {planes}")]
    InvalidPlaneReference { plane: u32, planes: usize },
    /// A plane-height table is empty, too large, or has the wrong length.
    #[error("surface ID u32::MAX is reserved")]
    InvalidSurfaceId,
    #[error("surface IDs exceed the GPU storage buffer limit")]
    TooManySurfaces,
    #[error("map line coordinates must be finite")]
    InvalidMapLine,
    #[error("too many map lines")]
    TooManyMapLines,
    #[error(
        "map view centre, scale, line width and grid must be finite, with a positive grid spacing"
    )]
    InvalidMapView,
    #[error("screen palette must have 256 RGBA8 colours")]
    InvalidScreenPalette,
    #[error("screen images must be non-empty with two bytes per texel")]
    InvalidScreenImage,
    #[error("screen images do not fit in one GPU texture")]
    ScreenAtlasTooLarge,
    #[error("screen sprite references an unknown image or is not finite")]
    InvalidScreenSprite,
    #[error("plane-height table has {actual} entries; {expected} required")]
    PlaneHeightCount { expected: usize, actual: usize },
    /// A plane height or texture anchor is not a finite usable value.
    #[error("scene plane heights and texture anchors must be finite")]
    InvalidPlaneHeight,
    /// A vertex references a sector the light table does not have.
    #[error("scene vertex references light sector {sector} of {sectors}")]
    InvalidLightReference { sector: u32, sectors: usize },
    /// A sector-light table is empty or has the wrong length.
    #[error("sector-light table has {actual} entries; {expected} required")]
    SectorLightCount { expected: usize, actual: usize },
    /// A per-batch material table does not match the uploaded batches.
    #[error("batch-material table has {actual} entries; {expected} required")]
    BatchMaterialCount { expected: usize, actual: usize },
    /// The colormap has fewer rows than classic shading selects from.
    #[error("scene colormap has {rows} rows; at least {required} required")]
    TooFewColormapRows { rows: u32, required: u32 },
}

/// Layouts, pipelines and passes that depend only on the device and the
/// output format. Every pipeline the renderer creates at start-up belongs
/// here, so the GPU smoke test builds exactly what the renderer builds.
struct DevicePipelines {
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_pipeline: wgpu::RenderPipeline,
    camera_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    scene_pipeline: wgpu::RenderPipeline,
    scene_surface_pipeline: wgpu::RenderPipeline,
    visibility: VisibilityPass,
    map: MapRenderer,
    screen: ScreenRenderer,
}

impl DevicePipelines {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let image_bind_group_layout = create_bind_group_layout(device);
        let image_pipeline =
            create_pipeline(device, &image_bind_group_layout, format);
        let camera_layout = create_camera_layout(device);
        let material_layout = create_material_layout(device);
        let scene_pipeline = create_scene_pipeline(
            device,
            &camera_layout,
            &material_layout,
            format,
            false,
        );
        let scene_surface_pipeline = create_scene_pipeline(
            device,
            &camera_layout,
            &material_layout,
            format,
            true,
        );
        Self {
            image_bind_group_layout,
            image_pipeline,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            visibility: VisibilityPass::new(device),
            map: MapRenderer::new(device, format),
            screen: ScreenRenderer::new(device, format),
        }
    }
}

/// Owns GPU state for one native presentation surface.
pub struct Renderer<'window> {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'window>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_pipeline: wgpu::RenderPipeline,
    image: Option<UploadedImage>,
    camera_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    scene_pipeline: wgpu::RenderPipeline,
    /// The scene pipeline that also writes surface IDs.
    scene_surface_pipeline: wgpu::RenderPipeline,
    scene: Option<UploadedScene>,
    visibility: VisibilityPass,
    visibility_enabled: bool,
    /// Per-pass GPU timing, when the device supports timestamps.
    timer: Option<GpuTimer>,
    map: MapRenderer,
    /// When set, the map replaces the scene.
    map_view: Option<MapView>,
    /// Images on the virtual screen, drawn over the scene or map.
    screen: ScreenRenderer,
    depth_target: DepthTarget,
    configured: bool,
}

impl<'window> Renderer<'window> {
    /// Initializes wgpu for a lifetime-bound native window target.
    pub fn new(
        target: NativeSurfaceTarget<'window>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        pollster::block_on(Self::new_async(target, size))
    }

    async fn new_async(
        target: NativeSurfaceTarget<'window>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        // GL on Linux needs the window system's display connection when the
        // instance is created; other backends and platforms do not.
        let descriptor = match DisplayConnection::of(&target) {
            Some(display) => {
                wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                    Box::new(display),
                )
            }
            None => {
                wgpu::InstanceDescriptor::new_without_display_handle_from_env()
            }
        };
        let instance = wgpu::Instance::new(descriptor);
        let surface = create_surface(&instance, target)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Redlink GPU device"),
                // Timestamps are optional; timing is reported unsupported
                // without them.
                required_features: adapter.features()
                    & wgpu::Features::TIMESTAMP_QUERY,
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await?;

        let initial_width = size.width.max(1);
        let initial_height = size.height.max(1);
        let configuration = surface
            .get_default_config(&adapter, initial_width, initial_height)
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
        } = DevicePipelines::new(&device, configuration.format);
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
            depth_target,
            configured,
        })
    }

    /// Waits for the display's refresh between frames when `enabled`, the
    /// default; otherwise presents as fast as frames are drawn, as frame
    /// measurements need.
    pub fn set_vsync(&mut self, enabled: bool) {
        self.configuration.present_mode = if enabled {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if self.configured {
            self.surface.configure(&self.device, &self.configuration);
        }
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
        target: NativeSurfaceTarget<'window>,
    ) -> Result<(), RenderError> {
        let surface = create_surface(&self.instance, target)?;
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
            self.scene_pipeline = create_scene_pipeline(
                &self.device,
                &self.camera_layout,
                &self.material_layout,
                configuration.format,
                false,
            );
            self.scene_surface_pipeline = create_scene_pipeline(
                &self.device,
                &self.camera_layout,
                &self.material_layout,
                configuration.format,
                true,
            );
            self.map.set_surface_format(&self.device, configuration.format);
            self.screen.set_surface_format(&self.device, configuration.format);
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
        )?;
        self.scene = Some(scene);
        self.image = None;
        self.configure_visibility();
        Ok(())
    }

    /// Enables or disables visible-surface sampling. While enabled, frames
    /// that draw the scene periodically report the surface IDs they show
    /// through [`Self::take_visible_surfaces`].
    pub fn set_surface_visibility(&mut self, enabled: bool) {
        self.visibility_enabled = enabled;
        self.configure_visibility();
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
        if let Some(scene) = &self.scene {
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
        if let Some(scene) = &self.scene {
            scene.update_sector_lights(&self.queue, sector_lights)?;
        }
        Ok(())
    }

    /// Updates the active scene's camera.
    pub fn set_camera(
        &mut self,
        position: [f32; 3],
        forward: [f32; 3],
    ) -> Result<(), RenderError> {
        if let Some(scene) = &self.scene {
            scene.update_camera(
                &self.queue,
                position,
                forward,
                self.configuration.width,
                self.configuration.height,
            )?;
        }
        Ok(())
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

    /// Replaces the images placed on the virtual screen, drawn over the
    /// scene or map in order.
    pub fn set_screen_sprites(
        &mut self,
        sprites: &[ScreenSprite],
    ) -> Result<(), RenderError> {
        self.screen.set_sprites(&self.device, &self.queue, sprites)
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

    /// Clears and presents one frame when the surface is drawable.
    pub fn draw(&mut self) -> Result<FrameStatus, RenderError> {
        if !self.configured {
            return Ok(FrameStatus::Suspended);
        }

        let (frame, reconfigure_after_present) = match self
            .surface
            .get_current_texture()
        {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.configuration);
                return Ok(FrameStatus::Reconfigured);
            }
            wgpu::CurrentSurfaceTexture::Lost => return Ok(FrameStatus::Lost),
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(FrameStatus::Unavailable);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::SurfaceValidation);
            }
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
                pass.set_pipeline(if with_ids.is_some() {
                    &self.scene_surface_pipeline
                } else {
                    &self.scene_pipeline
                });
                pass.set_bind_group(0, &scene.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, scene.vertex_buffer.slice(..));
                pass.set_index_buffer(
                    scene.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                for (batch, material) in
                    scene.batches.iter().zip(&scene.batch_materials)
                {
                    if let Some(material) = scene.materials.get(*material) {
                        pass.set_bind_group(1, &material.bind_group, &[]);
                        pass.draw_indexed(
                            batch.first_index
                                ..batch.first_index + batch.index_count,
                            0,
                            0..1,
                        );
                    }
                }
            } else if let Some(image) = &self.image {
                let viewport = aspect_fit_viewport(
                    SurfaceSize::new(
                        self.configuration.width,
                        self.configuration.height,
                    ),
                    SurfaceSize::new(image.width, image.height),
                );
                if let Some(viewport) = viewport {
                    pass.set_viewport(
                        viewport.x as f32,
                        viewport.y as f32,
                        viewport.width as f32,
                        viewport.height as f32,
                        0.0,
                        1.0,
                    );
                    pass.set_pipeline(&self.image_pipeline);
                    pass.set_bind_group(0, &image.bind_group, &[]);
                    pass.draw(0..6, 0..1);
                }
            }
        }
        if self.screen.has_sprites() {
            let mut pass =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Redlink screen pass"),
                    color_attachments: &[Some(
                        wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        },
                    )],
                    depth_stencil_attachment: None,
                    timestamp_writes: timer.and_then(|timer| {
                        timer.render_writes(TimedPass::Screen)
                    }),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            self.screen.draw(
                &self.queue,
                &mut pass,
                self.configuration.width,
                self.configuration.height,
            );
        }
        let passes = FramePasses {
            wrote_ids,
            visibility: self
                .visibility
                .record(&mut encoder, timer.and_then(GpuTimer::compute_writes)),
            screen: self.screen.has_sprites(),
        };
        if let Some(timer) = &mut self.timer {
            timer.resolve(&mut encoder, passes);
        }
        self.queue.submit([encoder.finish()]);
        self.visibility.end_frame();
        if let Some(timer) = &mut self.timer {
            timer.end_frame();
        }
        self.queue.present(frame);
        if reconfigure_after_present {
            self.surface.configure(&self.device, &self.configuration);
            Ok(FrameStatus::Reconfigured)
        } else {
            Ok(FrameStatus::Presented)
        }
    }
}

#[cfg(test)]
mod tests;
