struct Camera {
    view_projection: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

// Live `[floor, ceiling]` heights for every sector, in sector order.
@group(0) @binding(1)
var<storage, read> plane_heights: array<f32>;

// Must match `NO_PLANE` and the limit modes in scene.rs.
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
    @location(1) @interpolate(flat) surface: u32,
};

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    @location(1) surface: u32,
};

// planes: height plane, limit plane, limit mode, texture anchor plane.
// anchor: anchor offset in map units, reciprocal texture height.
@vertex
fn vertex_main(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) planes: vec4<u32>,
    @location(3) anchor: vec2<f32>,
    @location(4) surface: u32,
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
    output.surface = surface;
    return output;
}

fn shade(input: VertexOutput) -> vec4<f32> {
    let color = textureSample(wall_texture, wall_sampler, input.uv);
    if color.a == 0.0 {
        discard;
    }
    return color;
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return shade(input);
}

// Used on frames that sample visibility: also records the surface ID.
@fragment
fn fragment_with_surface(input: VertexOutput) -> SurfaceOutput {
    return SurfaceOutput(shade(input), input.surface);
}
