struct Melt {
    // Device pixels per classic row, device pixels per column, the column
    // count, then padding.
    parameters: vec4<f32>,
};

@group(0) @binding(0)
var start_screen: texture_2d<f32>;
@group(0) @binding(1)
var columns: texture_2d<f32>;
@group(0) @binding(2)
var<uniform> melt: Melt;

@vertex
fn vertex_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let positions = array(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(positions[vertex_index], 0.0, 1.0);
}

@fragment
fn fragment_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let last_column = i32(melt.parameters.z) - 1;
    let column = clamp(i32(position.x / melt.parameters.y), 0, last_column);
    let shift = floor(textureLoad(columns, vec2<i32>(column, 0), 0).r * melt.parameters.x);
    let y = i32(position.y - shift);
    if y < 0 {
        discard;
    }
    let size = vec2<i32>(textureDimensions(start_screen));
    let texel = min(vec2<i32>(i32(position.x), y), size - 1);
    return textureLoad(start_screen, texel, 0);
}
