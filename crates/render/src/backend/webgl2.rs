//! WebGL2's downlevel limits and scene data representation.

use std::borrow::Cow;

use bytemuck::Pod;

pub(crate) const MAX_TABLE_VALUES: usize = 4096;

#[cfg(target_arch = "wasm32")]
pub(super) const fn required_limits() -> wgpu::Limits {
    wgpu::Limits::downlevel_webgl2_defaults()
}

pub(crate) fn scene_shader() -> Cow<'static, str> {
    Cow::Borrowed(concat!(
        include_str!("webgl2/scene_tables.wgsl"),
        include_str!("../scene/scene.wgsl"),
        include_str!("../tint.wgsl"),
    ))
}

/// Lays `values` out four to a uniform vector, zero where there are none.
pub(crate) fn pack<T: Pod>(values: &[T]) -> Vec<[T; 4]> {
    let mut packed = vec![[T::zeroed(); 4]; MAX_TABLE_VALUES / 4];
    update(&mut packed, values);
    packed
}

/// Replaces all of `packed` with `values`.
pub(crate) fn update<T: Pod>(packed: &mut [[T; 4]], values: &[T]) {
    packed.fill([T::zeroed(); 4]);
    for (slot, value) in packed.as_flattened_mut().iter_mut().zip(values) {
        *slot = *value;
    }
}
