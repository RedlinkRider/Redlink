struct Camera {
    view_projection: mat4x4<f32>,
    position: vec4<f32>,
    right: vec4<f32>,
    forward: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(1) @binding(1)
var atlas: texture_2d<f32>;

@group(1) @binding(2)
var palette: texture_2d<f32>;

// The copy of the scene fuzz samples, and its parameters: device pixels per
// classic pixel, the darkening, and the level tic that moves the pattern.
@group(2) @binding(0)
var scene_copy: texture_2d<f32>;

@group(2) @binding(1)
var<uniform> fuzz: vec4<f32>;

struct SpriteInput {
    @location(0) anchor: vec3<f32>,
    @location(1) rect: vec4<u32>,
    @location(2) size: vec2<u32>,
    @location(3) offset: vec2<i32>,
    @location(4) light_level: i32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<u32>,
    @location(2) depth: f32,
    @location(3) @interpolate(flat) light_level: i32,
};

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    @location(1) surface_id: u32,
};

@vertex
fn vertex_main(
    @builtin(vertex_index) vertex_index: u32,
    sprite: SpriteInput,
) -> VertexOutput {
    let corners = array(
        vec2(0u, 0u), vec2(1u, 0u), vec2(1u, 1u),
        vec2(0u, 0u), vec2(1u, 1u), vec2(0u, 1u),
    );
    let texel = corners[vertex_index] * sprite.size;
    let horizontal = f32(i32(texel.x) - sprite.offset.x);
    let vertical = f32(sprite.offset.y - i32(texel.y));
    let world = sprite.anchor
        + camera.right.xyz * horizontal
        + vec3(0.0, vertical, 0.0);
    var output: VertexOutput;
    output.clip_position = camera.view_projection * vec4(world, 1.0);
    output.local = vec2<f32>(texel);
    output.rect = sprite.rect;
    output.depth = dot(world - camera.position.xyz, camera.forward.xyz);
    output.light_level = sprite.light_level;
    return output;
}

fn shade(input: VertexOutput) -> vec4<f32> {
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    let sample = textureLoad(atlas, vec2<i32>(texel), 0);
    if sample.g < 0.5 {
        discard;
    }
    let light = clamp((input.light_level >> 4) + i32(camera.position.w), 0, 15);
    let base = (15 - light) * 4;
    let fade = min(i32(2560.0 / max(input.depth, 1.0)), 47) / 2;
    var row = u32(clamp(base - fade, 0, 31));
    // A fixed colormap row, as for invulnerability, lights every sprite.
    if camera.right.w >= 0.0 {
        row = u32(camera.right.w);
    }
    let index = u32(sample.r * 255.0 + 0.5);
    return vec4(textureLoad(palette, vec2<i32>(i32(index), i32(row)), 0).rgb, 1.0);
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return shade(input);
}

@fragment
fn fragment_with_surface(input: VertexOutput) -> SurfaceOutput {
    var output: SurfaceOutput;
    output.color = shade(input);
    output.surface_id = 0xffffffffu;
    return output;
}

// A cheap integer hash for the fuzz pattern.
fn fuzz_hash(value: u32) -> u32 {
    var hash = value * 747796405u + 2891336453u;
    hash = ((hash >> ((hash >> 28u) + 4u)) ^ hash) * 277803737u;
    return (hash >> 22u) ^ hash;
}

// Shadow sprites show the scene behind them one classic pixel up or down,
// darkened. The shift follows a pattern of classic pixels that moves every
// tic, as the original's fuzz offsets cycle while drawn.
@fragment
fn fragment_fuzz(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    if textureLoad(atlas, vec2<i32>(texel), 0).g < 0.5 {
        discard;
    }
    let pixel = max(fuzz.x, 1.0);
    let cell = vec2<u32>(input.clip_position.xy / pixel);
    let hash = fuzz_hash(cell.x ^ fuzz_hash(cell.y ^ fuzz_hash(u32(fuzz.z))));
    let shift = select(-pixel, pixel, (hash & 1u) == 1u);
    let size = vec2<i32>(textureDimensions(scene_copy));
    let at = clamp(
        vec2<i32>(input.clip_position.xy + vec2(0.0, shift)),
        vec2(0),
        size - 1,
    );
    return vec4(textureLoad(scene_copy, at, 0).rgb * fuzz.y, 1.0);
}
