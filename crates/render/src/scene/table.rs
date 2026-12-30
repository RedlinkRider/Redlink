//! Shader lookup tables indexed by plane or sector.

use bytemuck::Pod;

use crate::backend::{RendererBackend, webgl2};
use crate::gpu;
use crate::mesh::TextureShift;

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
/// The sine or cosine 1 in the texture-scroll table; must match `scene.wgsl`.
const TURN_UNITS: f64 = (1 << 30) as f64;
/// Values of an entry of the texture-scroll table.
pub(super) const SCROLL_VALUES: usize = 4;
/// The most texels that table can hold before it wraps.
pub(super) const MAX_SCROLL: f32 = (1_u32 << 23) as f32;

/// The texture-scroll table: an entry for textures that stand still, then one
/// for each of `scrolls`, with its offset and the cosine and sine of its angle.
/// Whole units keep a scroll exact however long a level runs.
pub(super) fn scroll_values(scrolls: &[TextureShift]) -> Vec<i32> {
    let units = |texels: f64| (texels * SCROLL_UNITS).round() as i64 as i32;
    let turn = |part: f64| (part * TURN_UNITS).round() as i32;
    [TextureShift::default()]
        .iter()
        .chain(scrolls)
        .flat_map(|scroll| {
            let [x, y] = scroll.offset;
            let (sin, cos) = scroll.angle.sin_cos();
            // The shader turns the place on the map, and adds this.
            let turned = [x * cos - y * sin, x * sin + y * cos].map(units);
            [turned[0], turned[1], turn(cos), turn(sin)]
        })
        .collect()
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
