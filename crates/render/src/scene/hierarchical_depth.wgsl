// Reduces scene depth to a mip chain where each texel holds the farthest
// depth of the area it covers.

@group(0) @binding(0)
var depth: texture_depth_2d;

@group(0) @binding(1)
var source: texture_2d<f32>;

@group(0) @binding(2)
var destination: texture_storage_2d<r32float, write>;

// Last source offset covering `texel`: 1, or 2 where an odd-sized source
// leaves an extra row or column to the last texel.
fn last_offset(texel: vec2<u32>, size: vec2<u32>) -> vec2<u32> {
    let destination_size = textureDimensions(destination);
    return vec2<u32>(
        select(1u, 2u, size.x % 2u == 1u && texel.x + 1u == destination_size.x),
        select(1u, 2u, size.y % 2u == 1u && texel.y + 1u == destination_size.y),
    );
}

@compute @workgroup_size(8, 8)
fn from_depth(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(destination)) {
        return;
    }
    let size = textureDimensions(depth);
    let last = last_offset(id.xy, size);
    var farthest = 0.0;
    for (var y = 0u; y <= last.y; y += 1u) {
        for (var x = 0u; x <= last.x; x += 1u) {
            let at = min(id.xy * 2u + vec2(x, y), size - 1u);
            farthest = max(farthest, textureLoad(depth, at, 0));
        }
    }
    textureStore(destination, id.xy, vec4(farthest, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn from_level(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(destination)) {
        return;
    }
    let size = textureDimensions(source);
    let last = last_offset(id.xy, size);
    var farthest = 0.0;
    for (var y = 0u; y <= last.y; y += 1u) {
        for (var x = 0u; x <= last.x; x += 1u) {
            let at = min(id.xy * 2u + vec2(x, y), size - 1u);
            farthest = max(farthest, textureLoad(source, at, 0).x);
        }
    }
    textureStore(destination, id.xy, vec4(farthest, 0.0, 0.0, 0.0));
}
