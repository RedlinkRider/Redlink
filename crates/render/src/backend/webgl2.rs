//! WebGL2's downlevel limits and scene data representation.

use std::borrow::Cow;

pub(crate) const MAX_TABLE_VALUES: usize = 4096;

#[cfg(target_arch = "wasm32")]
pub(super) const fn required_limits() -> wgpu::Limits {
    wgpu::Limits::downlevel_webgl2_defaults()
}

const NATIVE_SCENE_TABLES: &str = r#"@group(0) @binding(1)
var<storage, read> plane_heights: array<f32>;

fn plane_height(index: u32) -> f32 {
    return plane_heights[index];
}

@group(0) @binding(2)
var<storage, read> sector_lights: array<i32>;

fn sector_light(index: u32) -> i32 {
    return sector_lights[index];
}"#;

const WEBGL2_SCENE_TABLES: &str = r#"struct PlaneHeightTable {
    values: array<vec4<f32>, 1024>,
};

@group(0) @binding(1)
var<uniform> plane_height_table: PlaneHeightTable;

fn plane_height(index: u32) -> f32 {
    return plane_height_table.values[index / 4u][index % 4u];
}

struct SectorLightTable {
    values: array<vec4<i32>, 1024>,
};

@group(0) @binding(2)
var<uniform> sector_light_table: SectorLightTable;

fn sector_light(index: u32) -> i32 {
    return sector_light_table.values[index / 4u][index % 4u];
}"#;

pub(crate) fn scene_shader() -> Cow<'static, str> {
    let shader = include_str!("../scene/scene.wgsl");
    Cow::Owned(shader.replace(NATIVE_SCENE_TABLES, WEBGL2_SCENE_TABLES))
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
