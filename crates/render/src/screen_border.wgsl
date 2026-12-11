struct Border {
    viewport: vec4<u32>,
    flat: vec4<u32>,
    page: vec4<f32>,
};

@group(0) @binding(1)
var atlas: texture_2d<f32>;

@group(0) @binding(2)
var palette: texture_2d<f32>;

@group(1) @binding(0)
var<uniform> border: Border;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vertex_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let points = array(
        vec2(-1.0, -1.0),
        vec2(3.0, -1.0),
        vec2(-1.0, 3.0),
    );
    var output: VertexOutput;
    output.position = vec4(points[vertex_index], 0.0, 1.0);
    return output;
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(input.position.xy);
    if pixel.x >= border.viewport.x
        && pixel.y >= border.viewport.y
        && pixel.x < border.viewport.x + border.viewport.z
        && pixel.y < border.viewport.y + border.viewport.w {
        discard;
    }
    let size = vec2<i32>(max(border.flat.zw, vec2<u32>(1u)));
    let texel = vec2<i32>(floor((input.position.xy - border.page.zw) / border.page.xy));
    let local = vec2<u32>(((texel % size) + size) % size);
    let sample = textureLoad(atlas, border.flat.xy + local, 0);
    if sample.g < 0.5 {
        discard;
    }
    let index = u32(sample.r * 255.0 + 0.5);
    return vec4(textureLoad(palette, vec2(index, 0u), 0).rgb, 1.0);
}
