struct Camera {
    view_projection: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

// Live `[floor, ceiling]` heights for every sector, in sector order.
@group(0) @binding(1)
var<storage, read> plane_heights: array<f32>;

// Live light level of every sector, in sector order.
@group(0) @binding(2)
var<storage, read> sector_lights: array<i32>;

// Lit palette: column = palette index, row = colormap (0 is brightest).
@group(0) @binding(3)
var colormap: texture_2d<f32>;

// Must match `NO_PLANE`, the limit modes and the surface codes in scene.rs.
const SURFACE_DARK_WALL: i32 = 1;
const SURFACE_BRIGHT_WALL: i32 = 2;
const SURFACE_PLANE: i32 = 3;
const NO_PLANE: u32 = 0xffffffffu;
const LIMIT_AT_MOST: u32 = 1u;
const LIMIT_AT_LEAST: u32 = 2u;

@group(1) @binding(0)
var wall_texture: texture_2d<f32>;

@group(1) @binding(1)
var wall_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Distance along the view direction, in map units.
    @location(1) depth: f32,
    // Sector light level and surface code.
    @location(2) @interpolate(flat) light: vec2<i32>,
};

// planes: height plane, limit plane, limit mode, texture anchor plane.
// anchor: anchor offset in map units, reciprocal texture height.
// shade: light sector, surface code.
@vertex
fn vertex_main(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) planes: vec4<u32>,
    @location(3) anchor: vec2<f32>,
    @location(4) shade: vec2<u32>,
) -> VertexOutput {
    var y = plane_heights[planes.x];
    if planes.z == LIMIT_AT_MOST {
        y = min(y, plane_heights[planes.y]);
    } else if planes.z == LIMIT_AT_LEAST {
        y = max(y, plane_heights[planes.y]);
    }
    var v = uv.y;
    if planes.w != NO_PLANE {
        v = (plane_heights[planes.w] + anchor.x - y) * anchor.y;
    }
    var output: VertexOutput;
    output.clip_position =
        camera.view_projection * vec4(position.x, y, position.z, 1.0);
    output.uv = vec2(uv.x, v);
    output.depth = output.clip_position.w;
    output.light = vec2(sector_lights[shade.x], i32(shade.y));
    return output;
}

// Classic colormap row for a sector light level at a view depth. Mirrors
// `classic_colormap_row` in scene.rs, which documents the derivation.
fn colormap_row(light_level: i32, surface: i32, depth: f32) -> i32 {
    var step = light_level >> 4u;
    if surface == SURFACE_DARK_WALL {
        step -= 1;
    } else if surface == SURFACE_BRIGHT_WALL {
        step += 1;
    }
    let start = (15 - clamp(step, 0, 15)) * 4;
    var fade: i32;
    if surface == SURFACE_PLANE {
        let band = min(i32(max(depth, 0.0) / 16.0), 127);
        fade = (160 / (band + 1)) / 2;
    } else {
        fade = min(i32(2560.0 / max(depth, 1.0)), 47) / 2;
    }
    return clamp(start - fade, 0, 31);
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Red is the palette index and green the coverage of the texel.
    let texel = textureSample(wall_texture, wall_sampler, input.uv);
    if texel.g < 0.5 {
        discard;
    }
    let index = i32(texel.r * 255.0 + 0.5);
    let row = colormap_row(input.light.x, input.light.y, input.depth);
    return vec4(textureLoad(colormap, vec2(index, row), 0).rgb, 1.0);
}
