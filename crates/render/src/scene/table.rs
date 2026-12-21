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
