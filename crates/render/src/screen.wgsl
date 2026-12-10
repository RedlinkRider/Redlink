// Paletted images on the viewport-sized screen: one instance per image,
// texels fetched exactly from an atlas so pixel art stays crisp.

struct Screen {
    // Device coordinates of the viewport's top-left corner.
    origin: vec2<f32>,
    // Device units per logical coordinate; y is negative because screen y
    // grows downwards.
    scale: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> screen: Screen;

// Red is the palette index and green the coverage of the texel.
@group(0) @binding(1)
var atlas: texture_2d<f32>;

// One row of 256 palette colours.
@group(0) @binding(2)
var palette: texture_2d<f32>;

// The copy of the scene fuzz samples, and its parameters.
@group(1) @binding(0)
var scene_copy: texture_2d<f32>;

@group(1) @binding(1)
var<uniform> fuzz: vec4<f32>;

struct SpriteInput {
    // Top-left corner in viewport logical coordinates.
    @location(0) position: vec2<f32>,
    // Atlas rectangle: x, y, width, height in texels.
    @location(1) scale: vec2<f32>,
    @location(2) rect: vec4<u32>,
    // Palette row: 0 is the plain palette, then the lit rows.
    @location(3) palette_row: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Position inside the image, in texels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<u32>,
    @location(2) @interpolate(flat) palette_row: u32,
};

@vertex
fn vertex_main(
    @builtin(vertex_index) vertex_index: u32,
    sprite: SpriteInput,
) -> VertexOutput {
    let corners = array(
        vec2(0.0, 0.0),
        vec2(1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 1.0),
    );
    let local = corners[vertex_index] * vec2<f32>(sprite.rect.zw);
    var output: VertexOutput;
    output.position = vec4(
        screen.origin
            + (sprite.position + local * sprite.scale) * screen.scale,
        0.0,
        1.0,
    );
    output.local = local;
    output.rect = sprite.rect;
    output.palette_row = sprite.palette_row;
    return output;
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    let sample = textureLoad(atlas, texel, 0);
    if sample.g < 0.5 {
        discard;
    }
    let index = u32(sample.r * 255.0 + 0.5);
    return vec4(textureLoad(palette, vec2(index, input.palette_row), 0).rgb, 1.0);
}

// An invisible player's weapon shows the scene behind it, shifted and
// darkened.
@fragment
fn fragment_fuzz(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = input.rect.xy
        + min(vec2<u32>(max(input.local, vec2(0.0))), input.rect.zw - 1u);
    if textureLoad(atlas, texel, 0).g < 0.5 {
        discard;
    }
    return fuzz_color(scene_copy, input.position.xy, fuzz);
}
