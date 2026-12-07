use std::ops::ControlFlow;

use crate::map::clear_color;
use crate::timing::{FramePasses, GpuTimer, TimedPass};
use crate::visibility::NO_SURFACE;
use crate::{FrameStatus, RenderError, Renderer, SurfaceSize};

impl Renderer<'_> {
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
        let scene_viewport = self.scene_viewport();
        let mut scene = self.scene.as_mut().filter(|_| self.map_view.is_none());
        let mut encoder = self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("Redlink frame encoder"),
            },
        );
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.device);
            timer.begin_frame();
        }
        if let (Some(scene), Some(pipeline)) =
            (scene.as_deref_mut(), self.gpu_culling.as_ref())
        {
            scene.record_gpu_culling(&mut encoder, &self.queue, pipeline);
        }
        let timer = self.timer.as_ref();
        let surface_ids = match &scene {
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
            let depth_attachment = scene.as_ref().map(|_| {
                wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_target.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }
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
        if self.map_view.is_none()
            && self.scene.is_some()
            && let (Some(hierarchy), Some(pipeline)) = (
                self.hierarchical_depth.as_ref(),
                self.hierarchical_depth_pipeline.as_ref(),
            )
        {
            hierarchy.record(&mut encoder, pipeline);
        }
        if self.map_view.is_none()
            && let (Some(scene), Some(pipeline)) =
                (self.scene.as_mut(), self.scene_pipeline.depth_test.as_ref())
        {
            scene.record_occlusion_probe(
                &mut encoder,
                &self.depth_target.view,
                scene_viewport,
                pipeline,
            );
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
        if let Some(scene) = &mut self.scene {
            scene.end_occlusion_probe();
        }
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
