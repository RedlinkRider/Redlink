// Automap lines: one instance per line, expanded to a screen-space quad of
// constant thickness with square caps.

struct MapView {
    center: vec2<f32>,
    // Normalized device units per map unit, per axis.
    scale: vec2<f32>,
    // Half the line thickness in normalized device units, per axis.
    half_width: vec2<f32>,
    // Non-zero when the target encodes sRGB, so colours must be linear.
    linear_output: u32,
    _padding: u32,
};

@group(0) @binding(0)
var<uniform> view: MapView;

struct LineInput {
    @location(0) start: vec2<f32>,
    @location(1) end: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(
        color / 12.92,
        pow((color + 0.055) / 1.055, vec3(2.4)),
        color > vec3(0.04045),
    );
}

@vertex
fn vertex_main(
    @builtin(vertex_index) vertex_index: u32,
    line: LineInput,
) -> VertexOutput {
    // Work in half-width units so the quad is isotropic on screen.
    let start = (line.start - view.center) * view.scale / view.half_width;
    let end = (line.end - view.center) * view.scale / view.half_width;
    let delta = end - start;
    let length = length(delta);
    let along = select(vec2(1.0, 0.0), delta / length, length > 1.0e-6);
    let across = vec2(-along.y, along.x);
    let corners = array(
        vec2(0.0, -1.0),
        vec2(1.0, -1.0),
        vec2(1.0, 1.0),
        vec2(0.0, -1.0),
        vec2(1.0, 1.0),
        vec2(0.0, 1.0),
    );
    let corner = corners[vertex_index];
    let point = mix(start - along, end + along, corner.x) + across * corner.y;

    var output: VertexOutput;
    output.position = vec4(point * view.half_width, 0.0, 1.0);
    if view.linear_output != 0u {
        output.color = vec4(srgb_to_linear(line.color.rgb), line.color.a);
    } else {
        output.color = line.color;
    }
    return output;
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
