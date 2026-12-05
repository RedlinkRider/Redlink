//! WebGL2's downlevel limits and scene data representation.

use std::borrow::Cow;

pub(crate) const MAX_TABLE_VALUES: usize = 4096;

#[cfg(target_arch = "wasm32")]
pub(super) const fn required_limits() -> wgpu::Limits {
    wgpu::Limits::downlevel_webgl2_defaults()
}

pub(crate) fn scene_shader() -> Cow<'static, str> {
    Cow::Borrowed(concat!(
        include_str!("webgl2/scene_tables.wgsl"),
        include_str!("../scene/scene.wgsl"),
    ))
}

pub(crate) fn pack_f32(values: &[f32]) -> Vec<[f32; 4]> {
    let mut packed = vec![[0.0; 4]; MAX_TABLE_VALUES / 4];
    update_f32(&mut packed, values);
    packed
}

pub(crate) fn update_f32(packed: &mut [[f32; 4]], values: &[f32]) {
    for row in packed.iter_mut() {
        *row = [0.0; 4];
    }
    for (index, value) in values.iter().copied().enumerate() {
        if let Some(slot) = packed.get_mut(index / 4)
            && let Some(component) = slot.get_mut(index % 4)
        {
            *component = value;
        }
    }
}

pub(crate) fn pack_i32(values: &[i32]) -> Vec<[i32; 4]> {
    let mut packed = vec![[0; 4]; MAX_TABLE_VALUES / 4];
    update_i32(&mut packed, values);
    packed
}

pub(crate) fn update_i32(packed: &mut [[i32; 4]], values: &[i32]) {
    for row in packed.iter_mut() {
        *row = [0; 4];
    }
    for (index, value) in values.iter().copied().enumerate() {
        if let Some(slot) = packed.get_mut(index / 4)
            && let Some(component) = slot.get_mut(index % 4)
        {
            *component = value;
        }
    }
}
