struct Camera {
    view_projection: mat4x4<f32>,
    // World-space eye position; w is the sky rows per unit of view slope.
    position: vec4<f32>,
    // Unit view direction projected on the ground in x and z; y and w are
    // unused.
    forward: vec4<f32>,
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
const SURFACE_SKY: i32 = 4;
const NO_PLANE: u32 = 0xffffffffu;
const LIMIT_AT_MOST: u32 = 1u;
const LIMIT_AT_LEAST: u32 = 2u;
// Masked-edge modes start here: +1 placed from the floor, +2 bottom edge.
const MODE_MASKED: u32 = 4u;

@group(1) @binding(0)
var wall_texture: texture_2d<f32>;

@group(1) @binding(1)
var wall_sampler: sampler;

// Linear colour a sky drawn with this material fades into above the
// texture's top edge; alpha is unused.
@group(1) @binding(2)
var<uniform> sky_cap: vec4<f32>;

// Must match `SKY_CAP_FADE_START` and `SKY_CAP_FADE_ROWS` in scene.rs.
const SKY_CAP_FADE_START: f32 = 32.0;
const SKY_CAP_FADE_ROWS: f32 = 64.0;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Distance along the view direction, in map units.
    @location(1) depth: f32,
    // Sector light level and surface code.
    @location(2) @interpolate(flat) light: vec2<i32>,
    // World-space offset from the eye.
    @location(3) view_offset: vec3<f32>,
    // Opaque ID reported by visible-surface sampling.
    @location(4) @interpolate(flat) surface_id: u32,
};

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    @location(1) surface_id: u32,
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
    @location(5) surface_id: u32,
) -> VertexOutput {
    var y = plane_heights[planes.x];
    var v = uv.y;
    if planes.z >= MODE_MASKED {
        // An edge of a texture hung once in the opening between two
        // sectors; planes.xy are their floors, each ceiling one entry on.
        let low = max(y, plane_heights[planes.y]);
        let high = max(
            low,
            min(plane_heights[planes.x + 1u], plane_heights[planes.y + 1u]),
        );
        let code = planes.z - MODE_MASKED;
        var top = high + anchor.x;
        if (code & 1u) != 0u {
            top = low + anchor.x;
        }
        y = top;
        if (code & 2u) != 0u {
            y = top - 1.0 / anchor.y;
        }
        y = clamp(y, low, high);
        v = (top - y) * anchor.y;
    } else {
        if planes.z == LIMIT_AT_MOST {
            y = min(y, plane_heights[planes.y]);
        } else if planes.z == LIMIT_AT_LEAST {
            y = max(y, plane_heights[planes.y]);
        }
        if planes.w != NO_PLANE {
            v = (plane_heights[planes.w] + anchor.x - y) * anchor.y;
        }
    }
    var output: VertexOutput;
    let world = vec3(position.x, y, position.z);
    output.clip_position = camera.view_projection * vec4(world, 1.0);
    output.view_offset = world - camera.position.xyz;
    output.uv = vec2(uv.x, v);
    output.depth = output.clip_position.w;
    output.light = vec2(sector_lights[shade.x], i32(shade.y));
    output.surface_id = surface_id;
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

// Sky row along a world-space direction before mirroring: negative above
// the texture's top edge. Mirrors `sky_row` in scene.rs.
fn sky_row(direction: vec3<f32>) -> f32 {
    // Depth along the level view direction, so a row is a screen row of
    // a level view; kept positive for views pitched far up or down.
    let depth = max(
        dot(direction.xz, camera.forward.xz),
        0.001 * length(direction),
    );
    return 100.0 - camera.position.w * direction.y / depth;
}

// Sky texel (column, row) seen along a world-space direction. Mirrors
// `classic_sky_texel` in scene.rs, which documents the derivation.
fn sky_texel(direction: vec3<f32>) -> vec2<f32> {
    let column = atan2(-direction.z, direction.x) * (1024.0 / 6.2831853);
    return vec2(column, abs(sky_row(direction)));
}

// Weight of the cap colour; mirrors `sky_cap_weight` in scene.rs.
fn sky_cap_weight(direction: vec3<f32>) -> f32 {
    return smoothstep(
        0.0,
        SKY_CAP_FADE_ROWS,
        SKY_CAP_FADE_START - sky_row(direction),
    );
}

fn lit_color(input: VertexOutput) -> vec4<f32> {
    let sky = input.light.y == SURFACE_SKY;
    var uv = input.uv;
    var cap_weight = 0.0;
    if sky {
        uv = sky_texel(input.view_offset)
            / vec2<f32>(textureDimensions(wall_texture));
        cap_weight = sky_cap_weight(input.view_offset);
    }
    // Red is the palette index and green the coverage of the texel.
    let texel = textureSample(wall_texture, wall_sampler, uv);
    if texel.g < 0.5 && cap_weight < 1.0 {
        discard;
    }
    let index = i32(texel.r * 255.0 + 0.5);
    // The sky is always drawn at full brightness.
    var row = 0;
    if !sky {
        row = colormap_row(input.light.x, input.light.y, input.depth);
    }
    let color = textureLoad(colormap, vec2(index, row), 0).rgb;
    return vec4(mix(color, sky_cap.rgb, cap_weight), 1.0);
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return lit_color(input);
}

// Used on frames that sample visibility: also records the surface ID.
@fragment
fn fragment_with_surface(input: VertexOutput) -> SurfaceOutput {
    return SurfaceOutput(lit_color(input), input.surface_id);
}
