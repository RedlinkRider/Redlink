struct Border {
    viewport: vec4<u32>,
    flat: vec4<u32>,
    page: vec4<f32>,
};

@group(0) @binding(1)
var atlas: texture_2d<f32>;

@group(0) @binding(2)
var palette: texture_2d<f32>;

// True colors, as in screen.wgsl.
@group(0) @binding(3)
var true_colors: texture_2d<f32>;

@group(0) @binding(4)
var tints: texture_2d<f32>;

@group(1) @binding(0)
var<uniform> border: Border;

@fragment
fn fragment_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(position.xy);
    if pixel.x >= border.viewport.x
        && pixel.y >= border.viewport.y
        && pixel.x < border.viewport.x + border.viewport.z
        && pixel.y < border.viewport.y + border.viewport.w {
        discard;
    }
    let size = vec2<i32>(max(border.flat.zw, vec2<u32>(1u)));
    let texel = vec2<i32>(floor((position.xy - border.page.zw) / border.page.xy));
    let local = vec2<u32>(((texel % size) + size) % size);
    let place = border.flat.xy + local;
    let sample = textureLoad(atlas, place, 0);
    if sample.g < 0.5 {
        discard;
    }
    if all(place < textureDimensions(true_colors)) {
        let own = textureLoad(true_colors, place, 0);
        if own.a >= 0.5 {
            return vec4(tinted(tints, own.rgb, 0), 1.0);
        }
    }
    let index = u32(sample.r * 255.0 + 0.5);
    return vec4(textureLoad(palette, vec2(index, 0u), 0).rgb, 1.0);
}
