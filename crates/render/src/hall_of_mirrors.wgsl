@group(0) @binding(0)
var kept_view: texture_2d<f32>;

@fragment
fn fragment_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(kept_view, vec2<i32>(position.xy), 0);
}
