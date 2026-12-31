//! Map-space line drawing for the automap.
//!
//! Lines stay in map coordinates on the GPU. The view is a uniform, so
//! panning and zooming upload nothing, and the vertex shader expands each
//! line instance into a quad of constant screen thickness.

use bytemuck::{Pod, Zeroable};

#[cfg(test)]
use crate::MapGrid;
use crate::gpu::{self, InstanceBuffer};
use crate::view::PixelRect;
use crate::{MapLine, MapLineSet, MapView, RenderError, SmallMap, SurfaceSize};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GpuMapLine {
    start: [f32; 2],
    end: [f32; 2],
    palette_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct MapUniform {
    center: [f32; 2],
    scale: [f32; 2],
    half_width: [f32; 2],
    linear_output: u32,
    darkness: f32,
    frame_size: [f32; 2],
    grid_origin: [f32; 2],
    grid_index: u32,
    grid_spacing: f32,
    grid_padding: [u32; 2],
}

pub(super) struct MapRenderer {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    darkness_pipeline: wgpu::RenderPipeline,
    grid_visible: bool,
    /// What a sprite with the small map shows.
    pub(super) small: Option<SmallMap>,
    uniform_buffer: wgpu::Buffer,
    palette: [[u8; 4]; 256],
    bind_group: wgpu::BindGroup,
    level: InstanceBuffer,
    markers: InstanceBuffer,
}

impl MapRenderer {
    pub(super) fn clear(&mut self) {
        self.level = line_buffer();
        self.markers = line_buffer();
        self.grid_visible = false;
        self.small = None;
    }

    pub(super) fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink map view layout"),
                entries: &[gpu::uniform_entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                )],
            });
        let uniform_buffer = gpu::uniform_buffer(
            device,
            "Redlink map view",
            std::mem::size_of::<MapUniform>() + 256 * 4,
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink map view bindings"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let [pipeline, grid_pipeline, darkness_pipeline] =
            create_pipelines(device, &layout, surface_format);
        Self {
            layout,
            pipeline,
            grid_pipeline,
            darkness_pipeline,
            grid_visible: false,
            small: None,
            uniform_buffer,
            palette: [[0; 4]; 256],
            bind_group,
            level: line_buffer(),
            markers: line_buffer(),
        }
    }

    /// Rebuilds the pipeline for a new surface format.
    pub(super) fn set_surface_format(
        &mut self,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
    ) {
        [self.pipeline, self.grid_pipeline, self.darkness_pipeline] =
            create_pipelines(device, &self.layout, surface_format);
    }

    pub(super) fn set_lines(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        set: MapLineSet,
        lines: &[MapLine],
    ) -> Result<(), RenderError> {
        let lines = gpu_lines(lines)?;
        let target = match set {
            MapLineSet::Level => &mut self.level,
            MapLineSet::Markers => &mut self.markers,
        };
        target
            .write(device, queue, &lines)
            .map_err(|_| RenderError::TooManyMapLines)
    }

    pub(super) fn set_palette(
        &mut self,
        queue: &wgpu::Queue,
        palette: &[[u8; 4]; 256],
    ) {
        self.palette = *palette;
        queue.write_buffer(
            &self.uniform_buffer,
            std::mem::size_of::<MapUniform>() as u64,
            bytemuck::cast_slice(palette),
        );
    }

    /// Uploads the view for a frame of `width` by `height` pixels.
    pub(super) fn set_view(
        &mut self,
        queue: &wgpu::Queue,
        view: &MapView,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> wgpu::Color {
        self.grid_visible = view.grid.is_some();
        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&map_uniform(view, format, width, height)),
        );
        #[expect(
            clippy::indexing_slicing,
            reason = "every u8 value is a valid index into a 256-entry palette"
        )]
        let background = self.palette[usize::from(view.background_index)];
        clear_color(background, format)
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        if self.grid_visible {
            pass.set_pipeline(&self.grid_pipeline);
            pass.draw(0..3, 0..1);
        }
        self.draw_lines(pass);
    }

    /// Draws the small map into the rectangle of a surface of `size` that
    /// starts at `from` and ends before `to`, in pixels. The pass then draws
    /// into the whole surface again.
    pub(super) fn draw_small(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
        size: SurfaceSize,
        [from, to]: [[f32; 2]; 2],
    ) {
        let SurfaceSize { width, height } = size;
        let [across, down] = [to[0] - from[0], to[1] - from[1]];
        let edge = |[x, y]: [f32; 2]| {
            let pixel = |it: f32, most: u32| (it.round() as u32).min(most);
            [pixel(x, width), pixel(y, height)]
        };
        let ([left, top], [right, bottom]) = (edge(from), edge(to));
        let Some(small) = self.small else { return };
        if left >= right || top >= bottom {
            return;
        }
        let view = MapView {
            center: small.center,
            scale: across / small.units_across / down,
            line_width: small.line_width * height as f32 / down,
            background_index: 0,
            grid: None,
        };
        let uniform = MapUniform {
            darkness: small.darkness,
            ..map_uniform(&view, format, across as u32, down as u32)
        };
        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
        pass.set_viewport(from[0], from[1], across, down, 0.0, 1.0);
        pass.set_scissor_rect(left, top, right - left, bottom - top);
        pass.set_bind_group(0, &self.bind_group, &[]);
        if small.darkness > 0.0 {
            pass.set_pipeline(&self.darkness_pipeline);
            pass.draw(0..3, 0..1);
        }
        self.draw_lines(pass);
        PixelRect::whole(width, height).set_viewport(pass);
    }

    fn draw_lines(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for lines in [&self.level, &self.markers] {
            if let Some(buffer) = lines.buffer()
                && lines.count() > 0
            {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..lines.count());
            }
        }
    }
}

const fn line_buffer() -> InstanceBuffer {
    InstanceBuffer::new("Redlink map lines")
}

fn gpu_lines(lines: &[MapLine]) -> Result<Vec<GpuMapLine>, RenderError> {
    lines
        .iter()
        .map(|line| {
            if line.start.iter().chain(&line.end).all(|value| value.is_finite())
            {
                Ok(GpuMapLine {
                    start: line.start,
                    end: line.end,
                    palette_index: u32::from(line.palette_index),
                })
            } else {
                Err(RenderError::InvalidMapLine)
            }
        })
        .collect()
}

fn map_uniform(
    view: &MapView,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> MapUniform {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let half_width = view.line_width.max(0.0);
    MapUniform {
        center: view.center,
        scale: [view.scale * 2.0 / aspect, view.scale * 2.0],
        // A floor of one pixel keeps lines visible at any size.
        half_width: [
            half_width.max(1.0 / height.max(1) as f32) / aspect,
            half_width.max(1.0 / height.max(1) as f32),
        ],
        linear_output: u32::from(format.is_srgb()),
        darkness: 0.0,
        frame_size: [width.max(1) as f32, height.max(1) as f32],
        grid_origin: view.grid.map_or([0.0; 2], |grid| grid.origin),
        grid_index: view.grid.map_or(0, |grid| u32::from(grid.palette_index)),
        grid_spacing: view.grid.map_or(1.0, |grid| grid.spacing),
        grid_padding: [0; 2],
    }
}

/// Converts an sRGB-encoded clear colour for the target format.
fn clear_color(color: [u8; 4], format: wgpu::TextureFormat) -> wgpu::Color {
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if !format.is_srgb() {
            value
        } else if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    wgpu::Color {
        r: channel(color[0]),
        g: channel(color[1]),
        b: channel(color[2]),
        a: f64::from(color[3]) / 255.0,
    }
}

/// Creates the pipelines of the lines, the grid and the darkness.
fn create_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> [wgpu::RenderPipeline; 3] {
    let shader = device.create_shader_module(wgpu::include_wgsl!("map.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink map pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let targets = [Some(wgpu::ColorTargetState {
        format: surface_format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let lines =
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Redlink map line pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuMapLine>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2,
                        1 => Float32x2,
                        2 => Uint32,
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
    let everywhere = |label, fragment, targets| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("grid_vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fragment),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let grid =
        everywhere("Redlink map grid pipeline", "grid_fragment", &targets);
    let mixed = [Some(wgpu::ColorTargetState {
        format: surface_format,
        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let darkness = everywhere(
        "Redlink small map darkness pipeline",
        "darkness_fragment",
        &mixed,
    );
    [lines, grid, darkness]
}

#[cfg(test)]
mod tests;
