//! Draws and presents one frame, and reads frames back as screenshots.

use std::ops::ControlFlow;

use crate::fuzz::SceneCopy;
use crate::gpu;
use crate::hall_of_mirrors::KeptView;
use crate::screen::ScreenTarget;
use crate::timing::{FramePasses, GpuTimer, TimedPass};
use crate::visibility::NO_SURFACE;
use crate::wipe::Wipe;
use crate::{FrameStatus, RenderError, Renderer};

impl Renderer<'_> {
    /// Clears and presents one frame when the surface is drawable.
    ///
    /// Calls `before_present` only after a frame has been acquired and
    /// submitted. Check [`FrameStatus`] for a skipped or lost surface.
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::SurfaceValidation`] if the surface rejects
    /// frame acquisition with a validation error.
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
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink frame encoder"),
            },
        );
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.device);
            timer.begin_frame();
        }
        let view =
            frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let wrote_ids =
            self.record_frame(&mut encoder, &frame.texture, &view, true);
        self.wipe.record(&mut encoder, &view);
        let timer = self.timer.as_ref();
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
        if let Some(scene) = &mut self.scene {
            scene.end_occlusion_probe();
        }
        if let Some(timer) = &mut self.timer {
            timer.end_frame();
        }
        before_present();
        self.queue.present(frame);
        if reconfigure_after_present && let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.configuration);
            Ok(FrameStatus::Reconfigured)
        } else {
            Ok(FrameStatus::Presented)
        }
    }

    /// Draws the current screen without presenting it and reads it back:
    /// the scene or map and the screen images, as the next presented frame
    /// would show them, without a wipe in progress. Waits for the GPU.
    /// See the [headless example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::NothingToCapture`] for an unconfigured target
    /// or [`RenderError::ScreenshotReadback`] if reading the pixels fails.
    pub fn screenshot(&mut self) -> Result<Screenshot, RenderError> {
        self.read_frame(false)
    }

    /// Reads the next frame as RGBA pixels, including any active screen melt.
    ///
    /// Works on a headless target without acquiring or presenting a surface.
    /// Like [`Self::screenshot`], this waits for GPU readback.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::screenshot`].
    ///
    /// ```no_run
    /// # fn inspect(renderer: &mut redlink_render::Renderer<'_>)
    /// # -> Result<(), redlink_render::RenderError> {
    /// let frame = renderer.screenshot_with_wipe()?;
    /// assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
    /// # Ok(())
    /// # }
    /// ```
    pub fn screenshot_with_wipe(&mut self) -> Result<Screenshot, RenderError> {
        self.read_frame(true)
    }

    fn read_frame(
        &mut self,
        include_wipe: bool,
    ) -> Result<Screenshot, RenderError> {
        if !self.configured {
            return Err(RenderError::NothingToCapture);
        }
        let (width, height) =
            (self.configuration.width, self.configuration.height);
        let format = self.configuration.format;
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&gpu::texture_descriptor(
            "Redlink screenshot",
            [width, height],
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC,
        ));
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bytes_per_row =
            (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink screenshot readback"),
            size: u64::from(bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink screenshot encoder"),
            },
        );
        self.record_frame(&mut encoder, &texture, &view, false);
        if include_wipe {
            self.wipe.record(&mut encoder, &view);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        wait_for_readback(&self.device, &staging)?;
        let swap_red_blue = matches!(
            format,
            wgpu::TextureFormat::Bgra8Unorm
                | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let rgba = {
            let mapped = staging
                .get_mapped_range(..)
                .map_err(|_| RenderError::ScreenshotReadback)?;
            screenshot_rows(&mapped, width, bytes_per_row, swap_red_blue)
        };
        staging.unmap();
        Ok(Screenshot { width, height, rgba })
    }

    /// Captures the current screen for the next wipe. An unconfigured target
    /// leaves the capture unchanged. See the [example](Self::set_wipe).
    pub fn capture_wipe_start(&mut self) {
        if !self.configured {
            return;
        }
        let texture = Wipe::start_target(
            &self.device,
            self.configuration.format,
            (self.configuration.width, self.configuration.height),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink wipe capture encoder"),
            },
        );
        self.record_frame(&mut encoder, &texture, &view, false);
        self.queue.submit([encoder.finish()]);
        self.wipe.set_start(texture);
    }

    /// Melts the captured start screen with each column `distances` classic
    /// rows down, or drops it when `None`.
    ///
    /// Columns divide the screen into equal widths. Empty slices, slices
    /// larger than [`Self::max_texture_dimension_2d`] and updates without a
    /// captured start image leave the wipe unchanged.
    ///
    /// ```no_run
    /// use redlink_render::Renderer;
    ///
    /// fn begin(renderer: &mut Renderer<'_>) {
    ///     renderer.capture_wipe_start();
    ///     if renderer.has_wipe_start() {
    ///         renderer.set_wipe(Some(&[0.0, -4.0, -8.0, -12.0]));
    ///     }
    /// }
    ///
    /// fn end(renderer: &mut Renderer<'_>) {
    ///     renderer.set_wipe(None);
    /// }
    /// ```
    pub fn set_wipe(&mut self, distances: Option<&[f32]>) {
        match distances {
            Some(distances) => self.wipe.set_columns(
                &self.device,
                &self.queue,
                distances,
                (self.configuration.width, self.configuration.height),
            ),
            None => self.wipe.end(),
        }
    }

    /// Whether a start screen waits to melt. See the [example](Self::set_wipe).
    #[must_use]
    pub const fn has_wipe_start(&self) -> bool {
        self.wipe.has_start()
    }

    /// Records the scene or map and the screen into `texture`, timing and
    /// sampling visibility only when `measured`. Returns whether it wrote
    /// surface IDs.
    fn record_frame(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        view: &wgpu::TextureView,
        measured: bool,
    ) -> bool {
        let background = self.prepare_background();
        let kept_view = self.kept_view();
        let (world_texture, world_view, world_load) = match &kept_view {
            Some(kept) if kept.drawn => {
                (&kept.texture, &kept.view, wgpu::LoadOp::Load)
            }
            Some(kept) => {
                (&kept.texture, &kept.view, wgpu::LoadOp::Clear(background))
            }
            None => (texture, view, wgpu::LoadOp::Clear(background)),
        };
        let wrote_ids =
            self.record_main_pass(encoder, world_view, world_load, measured);
        self.record_fuzz(encoder, world_texture, world_view);
        if measured {
            self.record_occlusion_probe(encoder);
        }
        if kept_view.is_some() {
            self.hall_of_mirrors.record(encoder, view);
        }
        let timer = self.timer.as_ref().filter(|_| measured);
        self.screen.record_pass(
            &self.queue,
            encoder,
            &ScreenTarget {
                view,
                size: self.surface_size(),
                bordered: self.bordered_area(),
                scene_copy: self
                    .scene_copy
                    .as_ref()
                    .and_then(SceneCopy::bind_group),
                map: self.map_view.is_none().then_some(&self.map),
                format: self.configuration.format,
            },
            timer.and_then(|timer| timer.render_writes(TimedPass::Screen)),
        );
        wrote_ids
    }

    const fn shows_scene(&self) -> bool {
        self.scene.is_some() && self.map_view.is_none()
    }

    /// Uploads the map's view, when it shows, and returns the colour behind
    /// the scene or map.
    fn prepare_background(&mut self) -> wgpu::Color {
        match &self.map_view {
            Some(map_view) => self.map.set_view(
                &self.queue,
                map_view,
                self.configuration.format,
                self.configuration.width,
                self.configuration.height,
            ),
            None => wgpu::Color {
                r: 0.025,
                g: 0.035,
                b: 0.055,
                a: if self.transparent_background { 0.0 } else { 1.0 },
            },
        }
    }

    /// The hall of mirrors' texture, when the scene is drawn into it instead
    /// of the frame.
    // QUIRK: the world view is never cleared, so what a frame leaves undrawn
    // shows the previous one, as in `R_RenderPlayerView`. Switched by
    // `hall_of_mirrors`.
    fn kept_view(&mut self) -> Option<KeptView> {
        if !self.shows_scene() || self.transparent_background {
            self.hall_of_mirrors.forget();
            return None;
        }
        self.hall_of_mirrors.target(
            &self.device,
            self.configuration.format,
            (self.configuration.width, self.configuration.height),
        )
    }

    /// Records the map, the scene with its lit sprites or the presented
    /// image. Returns whether it wrote surface IDs.
    fn record_main_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        measured: bool,
    ) -> bool {
        let viewport = self.scene_viewport();
        let surface = self.surface_size();
        let mut scene = self.scene.as_mut().filter(|_| self.map_view.is_none());
        if let (Some(scene), Some(pipeline)) = (&mut scene, &self.gpu_culling) {
            scene.record_gpu_culling(encoder, &self.queue, pipeline);
        }
        let surface_ids = match &scene {
            Some(_) if measured => self.visibility.begin_frame(),
            _ => None,
        };
        let writes_ids = surface_ids.is_some();
        let color = Some(gpu::color_attachment(view, load));
        let with_ids = surface_ids.map(|ids| {
            let no_surface = wgpu::Color {
                r: f64::from(NO_SURFACE),
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            let load = wgpu::LoadOp::Clear(no_surface);
            [color.clone(), Some(gpu::color_attachment(ids, load))]
        });
        let depth = scene.as_ref().map(|_| {
            gpu::depth_attachment(
                &self.depth_target.view,
                wgpu::LoadOp::Clear(1.0),
            )
        });
        let timer = self.timer.as_ref().filter(|_| measured);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink clear pass"),
            color_attachments: with_ids
                .as_ref()
                .map_or(std::slice::from_ref(&color), |both| both.as_slice()),
            depth_stencil_attachment: depth,
            timestamp_writes: timer
                .and_then(|timer| timer.render_writes(TimedPass::Main)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.map_view.is_some() {
            self.map.draw(&mut pass);
        } else if let Some(scene) = scene {
            viewport.set_viewport(&mut pass);
            let pipelines = self
                .scene_surface_pipeline
                .as_ref()
                .filter(|_| writes_ids)
                .unwrap_or(&self.scene_pipeline);
            scene.draw(&mut pass, pipelines);
            self.world_sprites.draw(&mut pass, writes_ids);
            scene.draw_blended(
                &mut pass,
                pipelines,
                &self.world_sprites,
                writes_ids,
            );
        } else if let Some(image) = &self.image {
            image.draw(&mut pass, &self.image_pipeline, surface);
        }
        writes_ids
    }

    /// Copies the finished scene from `texture` when any fuzz will sample
    /// it, and draws the world's fuzz sprites over `view`.
    fn record_fuzz(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        view: &wgpu::TextureView,
    ) {
        let viewport = self.scene_viewport();
        let world_fuzz = self.shows_scene() && self.world_sprites.has_fuzz();
        if !world_fuzz && !self.screen.has_fuzz() {
            return;
        }
        let Some(copy) = &mut self.scene_copy else {
            return;
        };
        copy.capture(&self.device, &self.queue, encoder, texture);
        if world_fuzz && let Some(copy) = copy.bind_group() {
            self.world_sprites.draw_fuzz(
                encoder,
                view,
                &self.depth_target.view,
                viewport,
                copy,
            );
        }
    }

    fn record_occlusion_probe(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let viewport = self.scene_viewport();
        if self.map_view.is_none()
            && let (Some(scene), Some(pipeline)) =
                (&mut self.scene, &self.scene_pipeline.depth_test)
        {
            scene.record_occlusion_probe(
                encoder,
                &self.depth_target.view,
                viewport,
                pipeline,
            );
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
        let Some(surface) = &self.surface else {
            return Ok(ControlFlow::Break(FrameStatus::Unavailable));
        };
        Ok(match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => {
                ControlFlow::Continue((frame, false))
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                ControlFlow::Continue((frame, true))
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&self.device, &self.configuration);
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

/// A drawn frame read back from the GPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    /// Screenshot width in pixels.
    pub width: u32,
    /// Screenshot height in pixels.
    pub height: u32,
    /// Row-major RGBA8, as the screen shows it.
    pub rgba: Vec<u8>,
}

/// Waits until the GPU has written `staging` and the CPU can read it.
fn wait_for_readback(
    device: &wgpu::Device,
    staging: &wgpu::Buffer,
) -> Result<(), RenderError> {
    let (sender, receiver) = std::sync::mpsc::channel();
    staging.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|_| RenderError::ScreenshotReadback)?;
    receiver
        .recv()
        .map_err(|_| RenderError::ScreenshotReadback)?
        .map_err(|_| RenderError::ScreenshotReadback)
}

/// Unpads the rows of a copied texture and orders each pixel's channels as
/// RGBA.
fn screenshot_rows(
    copied: &[u8],
    width: u32,
    bytes_per_row: u32,
    swap_red_blue: bool,
) -> Vec<u8> {
    let row_bytes = width as usize * 4;
    let mut rgba = Vec::with_capacity(copied.len());
    for row in copied.chunks_exact(bytes_per_row as usize) {
        let (pixels, _) =
            row.get(..row_bytes).unwrap_or_default().as_chunks::<4>();
        for &[red, green, blue, alpha] in pixels {
            if swap_red_blue {
                rgba.extend_from_slice(&[blue, green, red, alpha]);
            } else {
                rgba.extend_from_slice(&[red, green, blue, alpha]);
            }
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::screenshot_rows;

    #[test]
    fn screenshot_rows_drop_the_padding_and_order_bgra_as_rgba() {
        let copied = [1, 2, 3, 4, 9, 9, 5, 6, 7, 8, 9, 9];
        assert_eq!(
            screenshot_rows(&copied, 1, 6, false),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(
            screenshot_rows(&copied, 1, 6, true),
            [3, 2, 1, 4, 7, 6, 5, 8]
        );
    }
}
