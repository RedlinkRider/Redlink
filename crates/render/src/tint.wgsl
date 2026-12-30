
// Light on true colors, shared by everything that has any. Each row of
// `tints` does to them what that row of the colormap does to the palette;
// see tint.rs.

// A true color under a colormap row, in linear light.
fn tinted(tints: texture_2d<f32>, color: vec3<f32>, row: i32) -> vec3<f32> {
    let own = vec4(color, 1.0);
    let lit = clamp(
        vec3(
            dot(textureLoad(tints, vec2(0, row), 0), own),
            dot(textureLoad(tints, vec2(1, row), 0), own),
            dot(textureLoad(tints, vec2(2, row), 0), own),
        ),
        vec3(0.0),
        vec3(1.0),
    );
    let shown = pow(lit, vec3(textureLoad(tints, vec2(3, row), 0).x));
    return select(
        pow((shown + 0.055) / 1.055, vec3(2.4)),
        shown / 12.92,
        shown <= vec3(0.04045),
    );
}
