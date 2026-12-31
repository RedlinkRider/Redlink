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
    // How much black covers what lies behind a small map.
    darkness: f32,
    // Frame size in pixels.
    frame_size: vec2<f32>,
    grid_origin: vec2<f32>,
    grid_index: u32,
    // Grid spacing in map units.
    grid_spacing: f32,
    // Four packed RGBA8 palette entries per uniform vector.
    palette: array<vec4<u32>, 64>,
};

@group(0) @binding(0)
var<uniform> view: MapView;

struct LineInput {
    @location(0) start: vec2<f32>,
    @location(1) end: vec2<f32>,
    @location(2) palette_index: u32,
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
    output.color = output_color(line.palette_index);
    return output;
}

fn output_color(index: u32) -> vec4<f32> {
    let color = unpack4x8unorm(view.palette[index / 4u][index % 4u]);
    if view.linear_output != 0u {
        return vec4(srgb_to_linear(color.rgb), color.a);
    }
    return color;
}

// A full-screen triangle; the grid is computed per pixel.
@vertex
fn grid_vertex(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let positions = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(positions[vertex_index], 0.0, 1.0);
}

@fragment
fn grid_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let device = vec2(
        pixel.x / view.frame_size.x * 2.0 - 1.0,
        1.0 - pixel.y / view.frame_size.y * 2.0,
    );
    let offset = view.center + device / view.scale - view.grid_origin;
    let nearest = abs(offset - round(offset / view.grid_spacing) * view.grid_spacing);
    // Map units to pixels, and the line's half width in pixels, per axis.
    let pixels_per_unit = view.scale * view.frame_size * 0.5;
    let half_width = view.half_width * view.frame_size * 0.5;
    if all(nearest * pixels_per_unit >= half_width) {
        discard;
    }
    return output_color(view.grid_index);
}

@fragment
fn darkness_fragment() -> @location(0) vec4<f32> {
    return vec4(0.0, 0.0, 0.0, view.darkness);
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
