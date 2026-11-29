//! Rendering infrastructure for Redlink.

use thiserror::Error;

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

/// Failure while initializing or driving the GPU presentation surface.
#[derive(Debug, Error)]
pub enum RenderError {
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
}

/// Owns GPU state for one native presentation surface.
pub struct Renderer<'window> {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'window>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    configured: bool,
}

impl<'window> Renderer<'window> {
    /// Initializes wgpu for a safe native window-handle provider.
    pub fn new(
        target: impl Into<wgpu::SurfaceTarget<'window>>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        pollster::block_on(Self::new_async(target, size))
    }

    async fn new_async(
        target: impl Into<wgpu::SurfaceTarget<'window>>,
        size: SurfaceSize,
    ) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        );
        let surface = instance.create_surface(target)?;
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
                required_features: wgpu::Features::empty(),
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
            configured,
        })
    }

    /// Replaces a lost surface using another handle provider for the same window.
    pub fn recreate_surface(
        &mut self,
        target: impl Into<wgpu::SurfaceTarget<'window>>,
    ) -> Result<(), RenderError> {
        let surface = self.instance.create_surface(target)?;
        let configuration = surface
            .get_default_config(
                &self.adapter,
                self.configuration.width,
                self.configuration.height,
            )
            .ok_or(RenderError::UnsupportedSurface)?;
        if self.configured {
            surface.configure(&self.device, &configuration);
        }
        self.surface = surface;
        self.configuration = configuration;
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
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink frame encoder"),
            },
        );
        {
            let color_attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.025,
                        g: 0.035,
                        b: 0.055,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let _clear_pass =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Redlink clear pass"),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
        }
        self.queue.submit([encoder.finish()]);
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
