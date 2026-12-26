@group(0) @binding(1)
var<storage, read> plane_heights: array<f32>;

fn plane_height(index: u32) -> f32 {
    return plane_heights[index];
}

@group(0) @binding(2)
var<storage, read> sector_lights: array<i32>;

fn sector_light(index: u32) -> i32 {
    return sector_lights[index];
}

@group(0) @binding(4)
var<storage, read> texture_scrolls: array<i32>;

fn texture_scroll(entry: u32) -> vec2<i32> {
    return vec2(texture_scrolls[2u * entry], texture_scrolls[2u * entry + 1u]);
}
