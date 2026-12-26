//! Shader lookup tables indexed by plane or sector.

use bytemuck::Pod;

use crate::backend::{RendererBackend, webgl2};
use crate::gpu;

/// Values the scene shader looks up by index: one per plane or sector.
pub(super) struct SceneTable<T> {
    buffer: wgpu::Buffer,
    len: usize,
    /// The values as a uniform buffer stores them, where the backend has no
    /// storage buffers.
    packed: Option<Vec<[T; 4]>>,
}

/// Units of a texel in the texture-scroll table; must match `scene.wgsl`.
const SCROLL_UNITS: f64 = 256.0;
/// The most texels that table can hold before it wraps.
pub(super) const MAX_SCROLL: f32 = (1_u32 << 23) as f32;

/// The texture-scroll table: two values for textures that stand still, then
/// two for each of `scrolls`. Whole units keep a scroll exact however long a
/// level runs.
pub(super) fn scroll_values(scrolls: &[[f64; 2]]) -> Vec<i32> {
    let units = |texels: f64| (texels * SCROLL_UNITS).round() as i64 as i32;
    let scrolled = scrolls.iter().flat_map(|scroll| scroll.map(units));
    [0, 0].into_iter().chain(scrolled).collect()
}

impl<T: Pod> SceneTable<T> {
    pub(super) fn new(
        device: &wgpu::Device,
        backend: RendererBackend,
        label: &str,
        values: &[T],
    ) -> Self {
        let packed =
            backend.uses_uniform_scene_tables().then(|| webgl2::pack(values));
        let binding = if packed.is_some() {
            wgpu::BufferUsages::UNIFORM
        } else {
            wgpu::BufferUsages::STORAGE
        };
        let buffer = gpu::filled_buffer(
            device,
            label,
            packed.as_ref().map_or_else(
                || bytemuck::cast_slice(values),
                |packed| bytemuck::cast_slice(packed),
            ),
            binding | wgpu::BufferUsages::COPY_DST,
        );
        Self { buffer, len: values.len(), packed }
    }

    pub(super) const fn len(&self) -> usize {
        self.len
    }

    pub(super) fn binding(&self) -> wgpu::BindingResource<'_> {
        self.buffer.as_entire_binding()
    }

    /// Replaces every value; the caller checks that the count is unchanged.
    pub(super) fn write(&mut self, queue: &wgpu::Queue, values: &[T]) {
        let bytes = match &mut self.packed {
            Some(packed) => {
                webgl2::update(packed, values);
                bytemuck::cast_slice(packed)
            }
            None => bytemuck::cast_slice(values),
        };
        queue.write_buffer(&self.buffer, 0, bytes);
    }
}
