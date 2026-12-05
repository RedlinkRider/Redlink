//! Visible-surface reporting.
//!
//! On a sampled frame the scene pass also writes each fragment's opaque
//! surface ID to an integer target. A compute pass reduces that target to a
//! bitset, which is copied to a staging buffer and read back asynchronously.
//! Only one readback is in flight, so a frame is sampled only once the
//! previous result has been collected and frames between samples pay no
//! extra cost. The renderer never interprets the IDs.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::RenderError;

/// The cleared ID value; must match `visibility.wgsl`.
pub(super) const NO_SURFACE: u32 = u32::MAX;
pub(super) const ID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const WORKGROUP_SIZE: u32 = 8;
/// The reduction samples a grid of at least this many rows; must match
/// `visibility.wgsl`.
const SAMPLE_ROWS: u32 = 240;

/// Distance in pixels between sampled pixels of a target `height` pixels
/// high, in both directions.
///
/// Reading every pixel dominated the reduction's cost. Classic Doom marks
/// lines at 320x200, so a grid of at least 240 rows, as fine as or finer
/// than the classic screen in both directions, keeps every surface classic
/// rendering would mark while reading far fewer pixels.
fn sample_stride(height: u32) -> u32 {
    (height / SAMPLE_ROWS).max(1)
}

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

/// Number of 32-bit bitset words needed for the largest surface ID.
pub(super) fn surface_words(
    surfaces: impl Iterator<Item = Option<u32>>,
) -> Result<u32, RenderError> {
    let mut words = 0;
    for surface in surfaces.flatten() {
        if surface == NO_SURFACE {
            return Err(RenderError::InvalidSurfaceId);
        }
        words = words.max(surface / 32 + 1);
    }
    Ok(words)
}

/// Decodes little-endian bitset words from mapped bytes.
fn decode_words(bytes: &[u8], out: &mut Vec<u32>) {
    out.clear();
    out.extend(
        bytes.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)),
    );
}

pub(super) struct VisibilityPass {
    layout: Option<wgpu::BindGroupLayout>,
    pipeline: Option<wgpu::ComputePipeline>,
    state: Option<VisibilityState>,
    /// Frames that recorded surface IDs for a readback.
    samples: u64,
    /// Whether the next frame that can sample should.
    requested: bool,
}

/// Resources sized for one scene and surface.
struct VisibilityState {
    _ids: wgpu::Texture,
    ids_view: wgpu::TextureView,
    bits: wgpu::Buffer,
    staging: wgpu::Buffer,
    staging_state: Arc<AtomicU8>,
    bind_group: wgpu::BindGroup,
    size: (u32, u32),
    words: u32,
    /// Whether this frame's scene pass writes surface IDs.
    sampling: bool,
}

impl VisibilityPass {
    pub(super) fn new(device: &wgpu::Device, supports_compute: bool) -> Self {
        if !supports_compute {
            return Self {
                layout: None,
                pipeline: None,
                state: None,
                samples: 0,
                requested: false,
            };
        }
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink visibility layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Uint,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage {
                                read_only: false,
                            },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let shader =
            device.create_shader_module(wgpu::include_wgsl!("visibility.wgsl"));
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Redlink visibility pipeline layout"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Redlink visibility pipeline"),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                cache: None,
            });
        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            state: None,
            samples: 0,
            requested: false,
        }
    }

    /// Sizes resources for `words` bitset words and a target of `size`
    /// pixels, or releases them when `words` is `None` or zero.
    pub(super) fn configure(
        &mut self,
        device: &wgpu::Device,
        words: Option<u32>,
        size: (u32, u32),
    ) {
        if self.layout.is_none() {
            return;
        }
        let words = words.filter(|&words| words > 0);
        let current =
            self.state.as_ref().map(|state| (state.words, state.size));
        if current == words.map(|words| (words, size)) {
            return;
        }
        self.state =
            words.and_then(|words| self.create_state(device, words, size));
    }

    fn create_state(
        &self,
        device: &wgpu::Device,
        words: u32,
        (width, height): (u32, u32),
    ) -> Option<VisibilityState> {
        let layout = self.layout.as_ref()?;
        let ids = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Redlink surface IDs"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ID_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let ids_view = ids.create_view(&wgpu::TextureViewDescriptor::default());
        let bytes = u64::from(words) * 4;
        let bits = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink visible surfaces"),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink visible surfaces readback"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink visibility bindings"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&ids_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: bits.as_entire_binding(),
                },
            ],
        });
        Some(VisibilityState {
            _ids: ids,
            ids_view,
            bits,
            staging,
            staging_state: Arc::new(AtomicU8::new(IDLE)),
            bind_group,
            size: (width, height),
            words,
            sampling: false,
        })
    }

    /// Asks for a sample on the next frame without a readback in flight.
    pub(super) const fn request(&mut self) {
        self.requested = true;
    }

    /// Decides whether this frame samples visibility: only when requested
    /// and no readback is in flight. Returns the ID target to attach to
    /// the scene pass when it does.
    pub(super) fn begin_frame(&mut self) -> Option<&wgpu::TextureView> {
        let state = self.state.as_mut()?;
        state.sampling = self.requested
            && state.staging_state.load(Ordering::Acquire) == IDLE;
        self.requested &= !state.sampling;
        state.sampling.then_some(&state.ids_view)
    }

    /// Records the reduction and readback copy after the scene pass.
    /// Returns whether this frame sampled, so the pass ran.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) -> bool {
        let Some(state) = self.state.as_ref().filter(|state| state.sampling)
        else {
            return false;
        };
        let Some(pipeline) = self.pipeline.as_ref() else {
            return false;
        };
        encoder.clear_buffer(&state.bits, 0, None);
        {
            let mut pass =
                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Redlink visibility pass"),
                    timestamp_writes: timestamps,
                });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &state.bind_group, &[]);
            let stride = sample_stride(state.size.1.max(1));
            pass.dispatch_workgroups(
                state.size.0.max(1).div_ceil(stride).div_ceil(WORKGROUP_SIZE),
                state.size.1.max(1).div_ceil(stride).div_ceil(WORKGROUP_SIZE),
                1,
            );
        }
        encoder.copy_buffer_to_buffer(&state.bits, 0, &state.staging, 0, None);
        true
    }

    /// Starts the asynchronous readback of a sampled frame after submission.
    pub(super) fn end_frame(&mut self) {
        let Some(state) = self.state.as_mut().filter(|state| state.sampling)
        else {
            return;
        };
        state.sampling = false;
        self.samples += 1;
        state.staging_state.store(MAPPING, Ordering::Release);
        let flag = Arc::clone(&state.staging_state);
        state.staging.map_async(wgpu::MapMode::Read, .., move |result| {
            let next = if result.is_ok() { READY } else { FAILED };
            flag.store(next, Ordering::Release);
        });
    }

    pub(super) const fn samples(&self) -> u64 {
        self.samples
    }

    /// Copies a completed result into `out` without blocking. Returns
    /// `false` when no new result is available.
    pub(super) fn collect(
        &mut self,
        device: &wgpu::Device,
        out: &mut Vec<u32>,
    ) -> bool {
        let Some(state) = self.state.as_ref() else {
            return false;
        };
        // A failed poll leaves the readback pending until a later frame.
        let _ = device.poll(wgpu::PollType::Poll);
        match state.staging_state.load(Ordering::Acquire) {
            READY => {
                let copied = state.staging.get_mapped_range(..).map(|bytes| {
                    decode_words(&bytes, out);
                });
                state.staging.unmap();
                state.staging_state.store(IDLE, Ordering::Release);
                copied.is_ok()
            }
            FAILED => {
                state.staging_state.store(IDLE, Ordering::Release);
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
