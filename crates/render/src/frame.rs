use std::ops::ControlFlow;

use crate::fuzz::SceneCopy;
use crate::map::clear_color;
use crate::timing::{FramePasses, GpuTimer, TimedPass};
use crate::visibility::NO_SURFACE;
use crate::wipe::Wipe;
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
        if reconfigure_after_present {
            self.surface.configure(&self.device, &self.configuration);
            Ok(FrameStatus::Reconfigured)
        } else {
            Ok(FrameStatus::Presented)
        }
    }

    /// Draws the current screen into the start screen of the next wipe.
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

    /// Whether a start screen waits to melt.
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
        let (viewport_x, viewport_y, viewport_width, viewport_height) =
            scene_viewport;
        if let (Some(scene), Some(pipeline)) =
            (scene.as_deref_mut(), self.gpu_culling.as_ref())
        {
            scene.record_gpu_culling(
                &self.device,
                encoder,
                &self.queue,
                pipeline,
                self.hierarchical_depth.as_ref().map(|hierarchy| {
                    (
                        hierarchy,
                        [
                            viewport_x,
                            viewport_y,
                            viewport_width,
                            viewport_height,
                        ]
                        .map(|value| value as f32),
                    )
                }),
            );
        }
        let two_phases =
            scene.as_ref().is_some_and(|scene| scene.culls_in_two_phases());
        let timer = self.timer.as_ref().filter(|_| measured);
        let surface_ids = match &scene {
            Some(_) if measured => self.visibility.begin_frame(),
            _ => None,
        };
        let wrote_ids = surface_ids.is_some();
        // With occlusion, the scene is drawn in two passes, between which
        // the first pass's depth is reduced and the rest of the scene culled.
        for second in [false, true] {
            if second {
                if !two_phases {
                    break;
                }
                if let (
                    Some(scene),
                    Some(hierarchy),
                    Some(reduce),
                    Some(cull),
                ) = (
                    scene.as_deref(),
                    self.hierarchical_depth.as_ref(),
                    self.hierarchical_depth_pipeline.as_ref(),
                    self.gpu_culling.as_ref(),
                ) {
                    hierarchy.record(encoder, reduce);
                    scene.record_second_culling(encoder, cull);
                }
            }
            let load = |clear| {
                if second {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(clear)
                }
            };
            let color = Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: load(background),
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
                            load: load(wgpu::Color {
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
                        load: if second {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(1.0)
                        },
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }
            });
            let last = second || !two_phases;
            let mut pass =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Redlink clear pass"),
                    color_attachments,
                    depth_stencil_attachment: depth_attachment,
                    timestamp_writes: timer.and_then(|timer| {
                        timer.render_writes_part(TimedPass::Main, !second, last)
                    }),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            if self.map_view.is_some() {
                self.map.draw(&mut pass);
            } else if let Some(scene) = scene.as_deref_mut() {
                pass.set_viewport(
                    viewport_x as f32,
                    viewport_y as f32,
                    viewport_width as f32,
                    viewport_height as f32,
                    0.0,
                    1.0,
                );
                let pipelines = if with_ids.is_some() {
                    self.scene_surface_pipeline
                        .as_ref()
                        .unwrap_or(&self.scene_pipeline)
                } else {
                    &self.scene_pipeline
                };
                if second {
                    scene.draw_second_phase(&mut pass, pipelines);
                } else {
                    scene.draw(&mut pass, pipelines);
                }
                if last {
                    self.world_sprites.draw(&mut pass, with_ids.is_some());
                }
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
        let world_fuzz = self.map_view.is_none()
            && self.scene.is_some()
            && self.world_sprites.has_fuzz();
        if (world_fuzz || self.screen.has_fuzz())
            && let Some(copy) = &mut self.scene_copy
        {
            copy.capture(&self.device, &self.queue, encoder, texture);
        }
        let copy = self.scene_copy.as_ref().and_then(SceneCopy::bind_group);
        if world_fuzz && let Some(copy) = copy {
            self.world_sprites.draw_fuzz(
                encoder,
                (view, &self.depth_target.view),
                scene_viewport,
                copy,
            );
        }
        if measured
            && self.map_view.is_none()
            && let (Some(scene), Some(pipeline)) =
                (self.scene.as_mut(), self.scene_pipeline.depth_test.as_ref())
        {
            scene.record_occlusion_probe(
                encoder,
                &self.depth_target.view,
                scene_viewport,
                pipeline,
            );
        }
        let wide = self.configuration.width as f32 * 240.0
            / self.configuration.height.max(1) as f32
            > 320.0;
        // The map covers the whole width above the status bar, which the
        // border flanks on wide screens.
        let screen_border = if self.map_view.is_some() {
            (self.scene.is_some() && self.screen_blocks <= 10 && wide)
                .then(|| self.map_area())
        } else {
            (self.scene.is_some()
                && self.screen_blocks <= 10
                && (self.screen_blocks < 10 || wide))
                .then_some(scene_viewport)
        };
        self.screen.record_pass(
            &self.queue,
            encoder,
            view,
            (self.configuration.width, self.configuration.height),
            (screen_border, copy),
            timer.and_then(|timer| timer.render_writes(TimedPass::Screen)),
        );
        wrote_ids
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
