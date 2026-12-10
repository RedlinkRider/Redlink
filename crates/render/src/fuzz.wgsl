
// Fuzz, shared by world and screen sprites: the scene behind a shadow
// sprite one classic pixel up or down, darkened. `fuzz` holds device pixels
// per classic pixel, the darkening, and the level tic that moves the
// pattern. Source: `R_DrawFuzzColumn`.

// A cheap integer hash for the fuzz pattern.
fn fuzz_hash(value: u32) -> u32 {
    var hash = value * 747796405u + 2891336453u;
    hash = ((hash >> ((hash >> 28u) + 4u)) ^ hash) * 277803737u;
    return (hash >> 22u) ^ hash;
}

// The shift follows a pattern of classic pixels that moves every tic, as the
// original's fuzz offsets cycle while drawn.
fn fuzz_color(
    copy: texture_2d<f32>,
    position: vec2<f32>,
    fuzz: vec4<f32>,
) -> vec4<f32> {
    let pixel = max(fuzz.x, 1.0);
    let cell = vec2<u32>(position / pixel);
    let hash = fuzz_hash(cell.x ^ fuzz_hash(cell.y ^ fuzz_hash(u32(fuzz.z))));
    let shift = select(-pixel, pixel, (hash & 1u) == 1u);
    let size = vec2<i32>(textureDimensions(copy));
    let at = clamp(vec2<i32>(position + vec2(0.0, shift)), vec2(0), size - 1);
    return vec4(textureLoad(copy, at, 0).rgb * fuzz.y, 1.0);
}
