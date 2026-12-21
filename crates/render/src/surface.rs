#[cfg(target_arch = "wasm32")]
use crate::BrowserBackend;
#[cfg(not(target_arch = "wasm32"))]
use crate::RendererSelection;
use crate::backend::RendererBackend;
use crate::fuzz::SceneCopy;
use crate::hall_of_mirrors::HallOfMirrors;
use crate::image::create_pipeline;
use crate::scene::{
    GpuCullingPipeline, create_depth_target, create_scene_pipelines,
};
use crate::timing::GpuTimer;
use crate::wipe::Wipe;
use crate::{DevicePipelines, RenderError, Renderer, SurfaceSize};

impl<'window> Renderer<'window> {
    /// Initializes wgpu with an owning display handle and a window on that display.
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
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::CreateSurface`], [`RenderError::RequestAdapter`],
    /// [`RenderError::RequestDevice`] or [`RenderError::UnsupportedSurface`]
    /// for the first step that fails.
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
        Self::new_with_selection(window, display, size, RendererSelection::Auto)
    }

    /// Initializes wgpu with a selected native backend and an owning display
    /// handle. See the [example](Self::new).
    ///
    /// # Errors
    ///
    /// Fails as [`Self::new`] does, also when no adapter has the backend.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new_with_selection(
        window: impl wgpu::WindowHandle + 'window,
        display: impl raw_window_handle::HasDisplayHandle
        + std::fmt::Debug
        + Send
        + Sync
        + 'static,
        size: SurfaceSize,
        selection: RendererSelection,
    ) -> Result<Self, RenderError> {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(display),
            );
        if let Some(backends) = selection.backends() {
            descriptor.backends = backends;
        }
        pollster::block_on(Self::new_async(window, descriptor, size))
    }

    /// Initializes a renderer without a window, which draws only into
    /// [`Renderer::screenshot`]. Without a hardware adapter it falls back to a
    /// software one. See the [example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::RequestAdapter`] or
    /// [`RenderError::RequestDevice`] without a usable adapter.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new_headless(
        size: SurfaceSize,
        selection: RendererSelection,
    ) -> Result<Self, RenderError> {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        if let Some(backends) = selection.backends() {
            descriptor.backends = backends;
        }
        let instance = wgpu::Instance::new(descriptor);
        pollster::block_on(Self::finish_initialization(instance, None, size))
    }

    /// Initializes a renderer against a browser WebGPU or WebGL2 canvas.
    ///
    /// It tries only `backend`. A canvas keeps the first kind of context it
    /// gives, so try another backend with a new canvas.
    ///
    /// # Errors
    ///
    /// Fails as the native constructors do, for the first step that fails.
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
        Self::finish_initialization(instance, Some(surface), size, canvas).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn new_from_instance(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'window>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        Self::finish_initialization(instance, Some(surface), size).await
    }

    async fn finish_initialization(
        instance: wgpu::Instance,
        surface: Option<wgpu::Surface<'window>>,
        size: SurfaceSize,
        #[cfg(target_arch = "wasm32")] canvas: web_sys::HtmlCanvasElement,
    ) -> Result<Self, RenderError> {
        let adapter = request_adapter(&instance, surface.as_ref()).await?;
        let backend = RendererBackend::from_wgpu(adapter.get_info().backend);
        let (device, queue) = request_device(&adapter, backend).await?;
        let initial = SurfaceSize::new(size.width.max(1), size.height.max(1))
            .fit_device(device.limits().max_texture_dimension_2d);
        let (configuration, copyable) = match &surface {
            Some(surface) => surface_configuration(surface, &adapter, initial)?,
            None => (headless_configuration(initial), true),
        };
        let format = configuration.format;
        let DevicePipelines {
            image_bind_group_layout,
            image_pipeline,
            camera_layout,
            material_layout,
            scene_pipeline,
            scene_surface_pipeline,
            gpu_culling,
            visibility,
            map,
            mut screen,
            mut world_sprites,
        } = DevicePipelines::new_for_backend(&device, format, backend);
        let scene_copy = copyable.then(|| SceneCopy::new(&device, format));
        let copy_layout = scene_copy.as_ref().map(|copy| &copy.layout);
        world_sprites.set_fuzz(&device, format, copy_layout);
        screen.set_fuzz(&device, format, copy_layout);
        let wipe = Wipe::new(&device, format);
        let hall_of_mirrors = HallOfMirrors::new(&device, format);
        let depth_target = create_depth_target(
            &device,
            configuration.width,
            configuration.height,
        );
        let timer = supports_timing(&device, backend)
            .then(|| GpuTimer::new(&device, &queue));
        let configured = size.is_renderable();
        if configured && let Some(surface) = &surface {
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
            gpu_culling,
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
            light: crate::ViewLight::default(),
            stretch_sky: false,
            dynamic_sky: false,
            scene_copy,
            gamma: 0,
            color_blind_filter: crate::ColorBlindFilter::Off,
            wipe,
            hall_of_mirrors,
            field_of_view_degrees: crate::DEFAULT_FIELD_OF_VIEW_DEGREES,
            transparent_background: false,
        })
    }

    /// Waits for the display's refresh between frames when `enabled`, the
    /// default; otherwise presents as fast as frames are drawn, as frame
    /// measurements need. Returns whether the surface can present that way:
    /// some offer only display-paced presentation, such as wgpu's GL backend
    /// outside Windows, and then keep waiting for the refresh.
    /// See the [example](Self::new).
    pub fn set_vsync(&mut self, enabled: bool) -> bool {
        self.configuration.present_mode = if enabled {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        let Some(surface) = &self.surface else {
            return enabled;
        };
        if self.configured {
            surface.configure(&self.device, &self.configuration);
        }
        enabled
            || presents_unpaced(
                &surface.get_capabilities(&self.adapter).present_modes,
            )
    }

    /// Replaces a lost surface using another handle provider for the same
    /// window. In a browser the canvas stays the same and `window` is not used.
    /// See the [example](Self::new).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::CreateSurface`] or
    /// [`RenderError::UnsupportedSurface`]. The renderer then keeps the lost
    /// surface.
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
        let (mut configuration, copyable) = surface_configuration(
            &surface,
            &self.adapter,
            self.surface_size(),
        )?;
        configuration.present_mode = self.configuration.present_mode;
        if self.configured {
            surface.configure(&self.device, &configuration);
        }
        if configuration.format != self.configuration.format {
            self.recreate_pipelines(configuration.format);
        }
        self.reset_fuzz(configuration.format, copyable);
        self.surface = Some(surface);
        self.configuration = configuration;
        self.configure_depth();
        self.configure_visibility();
        Ok(())
    }

    /// Recreates what start-up created for another output format.
    fn recreate_pipelines(&mut self, format: wgpu::TextureFormat) {
        let device = &self.device;
        self.image_pipeline =
            create_pipeline(device, &self.image_bind_group_layout, format);
        (self.scene_pipeline, self.scene_surface_pipeline) =
            create_scene_pipelines(
                device,
                &self.camera_layout,
                &self.material_layout,
                format,
                self.backend,
            );
        self.map.set_surface_format(device, format);
        self.screen.set_surface_format(device, format);
        self.world_sprites.set_surface_format(
            device,
            format,
            self.backend.supports_visibility(),
        );
        self.wipe.set_format(device, format);
        self.hall_of_mirrors.set_format(device, format);
    }

    /// Draws fuzz over a copy of the scene when the surface is `copyable`,
    /// and plain otherwise.
    fn reset_fuzz(&mut self, format: wgpu::TextureFormat, copyable: bool) {
        match &mut self.scene_copy {
            Some(copy) if copyable => copy.set_format(format),
            copy => {
                *copy = copyable.then(|| SceneCopy::new(&self.device, format));
            }
        }
        let copy_layout = self.scene_copy.as_ref().map(|copy| &copy.layout);
        self.world_sprites.set_fuzz(&self.device, format, copy_layout);
        self.screen.set_fuzz(&self.device, format, copy_layout);
    }

    /// Reconfigures presentation for a new physical pixel size.
    /// See the [example](Self::new).
    pub fn resize(&mut self, size: SurfaceSize) {
        self.configured = size.is_renderable();
        if !self.configured {
            return;
        }

        let size =
            size.fit_device(self.device.limits().max_texture_dimension_2d);
        self.configuration.width = size.width;
        self.configuration.height = size.height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.configuration);
        }
        self.configure_depth();
        self.configure_visibility();
    }

    /// Dimensions of the configured render target in pixels.
    /// See the [example](Self::new).
    #[must_use]
    pub const fn surface_size(&self) -> SurfaceSize {
        SurfaceSize::new(self.configuration.width, self.configuration.height)
    }

    /// Maximum width or height of one 2D texture on the selected device.
    /// See the [example](Self::new).
    #[must_use]
    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}

/// Whether a surface offering `modes` can present without waiting for the
/// display refresh, as `PresentMode::AutoNoVsync` then selects.
pub(super) fn presents_unpaced(modes: &[wgpu::PresentMode]) -> bool {
    modes.iter().any(|mode| {
        matches!(
            mode,
            wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox
        )
    })
}

/// The target a headless renderer draws into: an sRGB colour texture that
/// screenshots copy from, as a window's surface would show it.
fn headless_configuration(size: SurfaceSize) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        width: size.width,
        height: size.height,
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: Vec::new(),
        color_space: wgpu::SurfaceColorSpace::Srgb,
    }
}

/// An adapter that can present to `surface`, or any adapter without one,
/// falling back to a software adapter.
async fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, RenderError> {
    let request = |force_fallback_adapter| {
        instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter,
            compatible_surface: surface,
            ..Default::default()
        })
    };
    match request(false).await {
        Ok(adapter) => Ok(adapter),
        Err(_) if surface.is_none() => Ok(request(true).await?),
        Err(error) => Err(error.into()),
    }
}

async fn request_device(
    adapter: &wgpu::Adapter,
    backend: RendererBackend,
) -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    let required_limits = backend.required_limits();
    #[cfg(target_arch = "wasm32")]
    let required_limits = required_limits.using_resolution(adapter.limits());
    let device = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("Redlink GPU device"),
            // Timestamps are optional; timing is reported unsupported
            // without them. Without indirect counts, scenes are culled
            // on the CPU.
            required_features: adapter.features()
                & (wgpu::Features::TIMESTAMP_QUERY
                    | GpuCullingPipeline::FEATURE),
            required_limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        })
        .await?;
    Ok(device)
}

/// Whether passes can be timed on the GPU. GL timestamps were observed
/// running backwards between passes (Mesa, wgpu 30), so GL reports timing as
/// unsupported rather than misleading numbers.
fn supports_timing(device: &wgpu::Device, backend: RendererBackend) -> bool {
    device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
        && backend.wgpu_backend != wgpu::Backend::Gl
}

/// How to present to `surface`, and whether it can be copied, so fuzz can
/// sample the scene.
fn surface_configuration(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    size: SurfaceSize,
) -> Result<(wgpu::SurfaceConfiguration, bool), RenderError> {
    let mut configuration = surface
        .get_default_config(adapter, size.width, size.height)
        .ok_or(RenderError::UnsupportedSurface)?;
    let copyable = surface
        .get_capabilities(adapter)
        .usages
        .contains(wgpu::TextureUsages::COPY_SRC);
    if copyable {
        configuration.usage |= wgpu::TextureUsages::COPY_SRC;
    }
    Ok((configuration, copyable))
}
