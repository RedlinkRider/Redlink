struct Camera {
    view_projection: mat4x4<f32>,
    // World-space eye position; w is the light steps added to every sector
    // light (`extralight`).
    position: vec4<f32>,
    // Unit vector to the view's right; w is the fixed colormap row, or -1.
    right: vec4<f32>,
    // Unit view direction; w is unused.
    forward: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(1) @binding(1)
var atlas: texture_2d<f32>;

@group(1) @binding(2)
var palette: texture_2d<f32>;

// The true colors of the texels of `atlas`, in sRGB: alpha is 0 where the
// palette index counts instead. A single texel if no image has any.
@group(1) @binding(3)
var true_colors: texture_2d<f32>;

// What each row of the palette does to them; see tint.rs.
@group(1) @binding(4)
var tints: texture_2d<f32>;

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
    @location(5) floor_height: f32,
    @location(6) first_row: u32,
    // Shares of the sprite and of what is behind it, if translucent.
    @location(7) shares: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<u32>,
    @location(2) depth: f32,
    @location(3) @interpolate(flat) light_level: i32,
    @location(4) world_height: f32,
    @location(5) @interpolate(flat) floor_height: f32,
    // First row of its sector's colormap.
    @location(6) @interpolate(flat) first_row: u32,
    @location(7) @interpolate(flat) shares: vec2<f32>,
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
    let corner = corners[vertex_index];
    let texel = corner * sprite.size;
    let horizontal = f32(i32(texel.x) - sprite.offset.x);
    let vertical = f32(sprite.offset.y - i32(texel.y));
    let world = sprite.anchor
        + camera.right.xyz * horizontal
        + vec3(0.0, vertical, 0.0);
    var output: VertexOutput;
    output.clip_position = camera.view_projection * vec4(world, 1.0);
    // A picture of more detail has more texels than it is large.
    output.local = vec2<f32>(corner * sprite.rect.zw);
    output.rect = sprite.rect;
    output.depth = dot(world - camera.position.xyz, camera.forward.xyz);
    output.light_level = sprite.light_level;
    output.world_height = world.y;
    output.floor_height = sprite.floor_height;
    output.first_row = sprite.first_row;
    output.shares = sprite.shares;
    return output;
}

fn shade(input: VertexOutput) -> vec4<f32> {
    if input.world_height < input.floor_height {
        discard;
    }
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    let sample = textureLoad(atlas, vec2<i32>(texel), 0);
    if sample.g < 0.5 {
        discard;
    }
    // The wall light of `colormap_row` in scene.wgsl, without the contrast of
    // dark and bright walls.
    let light = clamp((input.light_level >> 4) + i32(camera.position.w), 0, 15);
    let base = (15 - light) * 4;
    let fade = min(i32(2560.0 / max(input.depth, 1.0)), 47) / 2;
    var row = input.first_row + u32(clamp(base - fade, 0, 31));
    // A fixed colormap row, as for invulnerability, lights every sprite.
    if camera.right.w >= 0.0 {
        row = u32(camera.right.w);
    }
    if all(texel < textureDimensions(true_colors)) {
        let own = textureLoad(true_colors, vec2<i32>(texel), 0);
        if own.a >= 0.5 {
            return vec4(tinted(tints, own.rgb, i32(row)), 1.0);
        }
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

// Blended by adding the scene times one minus alpha.
@fragment
fn fragment_translucent(input: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(shade(input).rgb * input.shares.x, 1.0 - input.shares.y);
}

// Shadow sprites show the scene behind them, shifted and darkened.
@fragment
fn fragment_fuzz(input: VertexOutput) -> @location(0) vec4<f32> {
    if input.world_height < input.floor_height {
        discard;
    }
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    if textureLoad(atlas, vec2<i32>(texel), 0).g < 0.5 {
        discard;
    }
    return fuzz_color(scene_copy, input.clip_position.xy, fuzz);
}
