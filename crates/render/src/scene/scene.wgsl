struct Camera {
    view_projection: mat4x4<f32>,
    // World-space eye position; w is the sky rows per unit of view slope,
    // or the view slope of half the view's height when the sky is stretched.
    position: vec4<f32>,
    // Unit view direction projected on the ground in x and z; y is the slope of
    // the view's pitch.
    forward: vec3<f32>,
    unused: u32,
    // x: light steps added to every sector light (`extralight`); y: the
    // fixed colormap row, or -1; z: whether the sky takes it too;
    // w: the sky mode, one of the SKY_ codes.
    lighting: vec4<i32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

// Lit palette: column = palette index, row = colormap (0 is brightest).
@group(0) @binding(3)
var colormap: texture_2d<f32>;

// What each of those rows does to true colors; see tint.rs.
@group(0) @binding(5)
var tints: texture_2d<f32>;

// Must match `NO_PLANE`, the limit modes and the surface codes in vertex.rs.
const SURFACE_DARK_WALL: i32 = 1;
const SURFACE_BRIGHT_WALL: i32 = 2;
const SURFACE_PLANE: i32 = 3;
const SURFACE_SKY: i32 = 4;
const SURFACE_BITS: u32 = 3u;
// How the sky's rows are placed. Must match `SkyMode` in mod.rs.
const SKY_STRETCHED: i32 = 1;
const SKY_DYNAMIC: i32 = 2;
// How a material is projected as sky. Must match `projection_code` in
// material.rs.
const PROJECT_TRANSFERRED: u32 = 2u;
const PROJECT_TRANSFERRED_UNMIRRORED: u32 = 3u;
// Must match shading.rs.
const SKY_ROWS_PER_SLOPE: f32 = 160.0;
const TRANSFERRED_SKY_ROWS_BELOW: f32 = 28.0;
const TRANSFERRED_SKY_OFFSET_PER_COLUMN: f32 = 64.0;
// Texels of scrolling after which a transferred sky starts over: a full turn,
// and a whole number of textures whose height is a power of two.
const SKY_SCROLL_PERIOD: i32 = 65536;
const NO_PLANE: u32 = 0xffffffffu;
const LIMIT_AT_MOST: u32 = 1u;
const LIMIT_AT_LEAST: u32 = 2u;
const LIMIT_PAST: u32 = 3u;
const LIMIT_EDGE: u32 = 4u;
// Masked-edge modes start here: +1 placed from the floor, +2 bottom edge,
// +4 and +8 same floor and ceiling, +16 and +32 no lower and upper texture,
// +64 sky ceiling.
const MODE_MASKED: u32 = 5u;

@group(1) @binding(0)
var wall_texture: texture_2d<f32>;

@group(1) @binding(1)
var wall_sampler: sampler;

// At the top and bottom: palette indices, in red, of the colours a sky drawn with this material
// fades into at its top and bottom edges. Alpha holds the edge's texture row: the sky's first row,
// and one past its last; rows outside them are transparent.
struct Material {
    top: vec4<f32>,
    bottom: vec4<f32>,
    // How it is projected as sky, and whether it has true colors.
    projection: vec4<u32>,
    // Shares of the material and of what lies behind it, if translucent.
    shares: vec4<f32>,
    // How a WAD lays the sky: the row on the horizon, texels per column and
    // per row of a classic sky, and 1. All 0 for any other sky.
    sky_layer: vec4<f32>,
    // Texels such a sky has scrolled across and down, then the one in front.
    sky_moved: vec4<f32>,
    // The same as `sky_layer` for a sky in front; all 0 without one.
    front_layer: vec4<f32>,
    // The first row of the sky in front and one past its last.
    front_edges: vec4<f32>,
};

@group(1) @binding(2)
var<uniform> material: Material;

// The sky in front, like `wall_texture`.
@group(1) @binding(3)
var front_texture: texture_2d<f32>;

// True colors in sRGB. Alpha is 0 where the palette index counts instead.
@group(1) @binding(4)
var true_colors: texture_2d<f32>;

// Must match `SKY_CAP_FADE_ROWS` in shading.rs.
const SKY_CAP_FADE_ROWS: f32 = 28.0;

struct VertexOutput {
    // Invariant, so the occlusion probe reproduces the stored depth.
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Distance along the view direction, in map units.
    @location(1) depth: f32,
    // Sector light level, surface code and first colormap row.
    @location(2) @interpolate(flat) light: vec3<i32>,
    // World-space offset from the eye.
    @location(3) view_offset: vec3<f32>,
    // Opaque ID reported by visible-surface sampling.
    @location(4) @interpolate(flat) surface_id: u32,
    // Source plane height relative to the eye; zero means no projection.
    @location(5) @interpolate(flat) projection_height: f32,
    // Signed distances from the rays through a step's far corners.
    @location(6) step_sides: vec2<f32>,
    // How far a floor's or ceiling's picture has scrolled.
    @location(7) @interpolate(flat) plane_scroll: vec2<i32>,
    // The cosine and sine of the angle it is turned by.
    @location(8) @interpolate(flat) plane_turn: vec2<f32>,
};

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    @location(1) surface_id: u32,
};

// Units of a texel in the texture-scroll table. Must match `SCROLL_UNITS` in
// table.rs.
const SCROLL_UNITS: i32 = 256;
// The cosine or sine 1 in that table. Must match `TURN_UNITS` in table.rs.
const TURN_UNITS: f32 = 1073741824.0;
// Map units that one unit of a plane's `uv` spans.
const PLANE_UNIT: f32 = 64.0;

// How far `moved` units shift a repeating texture `size` texels long, as a
// fraction of it.
fn repeated_scroll(moved: i32, size: i32) -> f32 {
    let whole = max(size, 1) * SCROLL_UNITS;
    return f32(moved % whole) / f32(whole);
}

// planes: height plane, limit plane, limit mode, texture anchor plane.
// anchor: anchor offset in map units, reciprocal texture height.
// shade: light sector, surface code with the colormap's entry above it.
// scroll: texture-scroll entry, texture width.
@vertex
fn vertex_main(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) planes: vec4<u32>,
    @location(3) anchor: vec2<f32>,
    @location(4) shade: vec2<u32>,
    @location(5) surface_id: u32,
    @location(6) scroll: vec2<u32>,
) -> VertexOutput {
    let surface = i32(shade.y & ((1u << SURFACE_BITS) - 1u));
    let shift = texture_scroll(scroll.x);
    let moved = shift.xy;
    var y = plane_height(planes.x);
    var v = uv.y;
    var hidden = false;
    if planes.z >= MODE_MASKED {
        // An edge of a texture hung once in the opening between two
        // sectors; planes.xy are their floors, each ceiling one entry on.
        // Mirrors `MaskedEdge::resolve_with` in mesh/mod.rs.
        let floor_b = plane_height(planes.y);
        let ceiling_a = plane_height(planes.x + 1u);
        let ceiling_b = plane_height(planes.y + 1u);
        let low = max(y, floor_b);
        let lowest_ceiling = min(ceiling_a, ceiling_b);
        let high = max(low, lowest_ceiling);
        let code = planes.z - MODE_MASKED;
        let open = lowest_ceiling > low;
        var floor_clip = low;
        if open && (code & 4u) != 0u && y == floor_b {
            floor_clip = -3.0e38;
        } else if open && ((code & 16u) != 0u || floor_b <= y) {
            // No lower wall: the own floor clips only below the eye.
            floor_clip = select(-3.0e38, y, camera.position.y > y);
        }
        var ceiling_clip = high;
        if open && (code & 8u) != 0u && ceiling_a == ceiling_b {
            ceiling_clip = 3.0e38;
        } else if open && ((code & 32u) != 0u || ceiling_b >= ceiling_a) {
            // No upper wall: the own ceiling clips only above the eye.
            let marked =
                camera.position.y < ceiling_a || (code & 64u) != 0u;
            ceiling_clip = select(3.0e38, max(ceiling_a, floor_clip), marked);
        }
        var top = high + anchor.x;
        if (code & 1u) != 0u {
            top = low + anchor.x;
        }
        // Hung only once, the texture itself moves.
        top += f32(moved.y) / f32(SCROLL_UNITS);
        y = top;
        if (code & 2u) != 0u {
            y = top - 1.0 / anchor.y;
        }
        y = clamp(y, floor_clip, ceiling_clip);
        v = (top - y) * anchor.y;
    } else {
        if planes.z == LIMIT_AT_MOST {
            y = min(y, plane_height(planes.y));
        } else if planes.z == LIMIT_AT_LEAST {
            y = max(y, plane_height(planes.y));
        } else if planes.z == LIMIT_PAST || planes.z == LIMIT_EDGE {
            let limit = plane_height(planes.y);
            hidden = select(y >= limit, y <= limit, (planes.x & 1u) != 0u);
        }
        if planes.w != NO_PLANE {
            let texture_height = i32(round(1.0 / anchor.y));
            v = (plane_height(planes.w) + anchor.x - y) * anchor.y
                + repeated_scroll(moved.y, texture_height);
        }
    }
    var output: VertexOutput;
    let world = vec3(position.x, y, position.z);
    let projected_flood = planes.w != NO_PLANE && surface == SURFACE_PLANE;
    var projection_height = 0.0;
    if projected_flood {
        projection_height = plane_height(planes.w) - camera.position.y;
        // Not seen from the wrong side of its source plane.
        hidden = select(
            projection_height >= 0.0,
            projection_height <= 0.0,
            (planes.w & 1u) != 0u,
        );
    }
    if hidden {
        // Collapse the whole surface before rasterization.
        output.clip_position = vec4(0.0, 0.0, 0.0, 1.0);
    } else {
        output.clip_position = camera.view_projection * vec4(world, 1.0);
    }
    output.view_offset = world - camera.position.xyz;
    let u = uv.x + repeated_scroll(moved.x, i32(scroll.y));
    if surface == SURFACE_PLANE {
        // `shade` adds the texel a projected flat shows, and the scrolling.
        v = uv.y;
    }
    output.uv = vec2(select(u, uv.x, surface == SURFACE_PLANE), v);
    output.plane_scroll = moved;
    output.plane_turn = vec2<f32>(shift.zw) / TURN_UNITS;
    output.step_sides = vec2(0.0);
    if planes.z == LIMIT_EDGE {
        let a = uv - camera.position.xz;
        let b = anchor - camera.position.xz;
        let ray = output.view_offset.xz;
        output.step_sides = vec2(a.x * ray.y - a.y * ray.x, ray.x * b.y - ray.y * b.x);
        output.uv = world.xz / PLANE_UNIT;
    }
    if surface == SURFACE_SKY {
        // The offsets of a transferred sky, in texels; see `shade`. A
        // stretched sky has a place of its own, which only scrolling moves.
        let scrolled =
            vec2<f32>(moved % (SKY_SCROLL_PERIOD * SCROLL_UNITS))
            / f32(SCROLL_UNITS);
        let placed = select(uv.y, 0.0, camera.lighting.w == SKY_STRETCHED);
        output.uv = vec2(uv.x, placed) + scrolled;
    }
    output.depth = output.clip_position.w;
    // A sector's own colormap replaces that of the view, but not in the sky.
    let colormap_entry = shade.y >> SURFACE_BITS;
    var first_row = 0;
    if colormap_entry != 0u {
        first_row = sector_light(colormap_entry - 1u);
    }
    output.light = vec3(sector_light(shade.x), surface, first_row);
    output.surface_id = surface_id;
    output.projection_height = projection_height;
    return output;
}

// Classic colormap row for a sector light level at a view depth. Mirrors
// `classic_colormap_row` in shading.rs, which documents the derivation.
fn colormap_row(light_level: i32, surface: i32, depth: f32) -> i32 {
    var step = (light_level >> 4u) + camera.lighting.x;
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

fn sky_is_defined() -> bool {
    return material.sky_layer.w != 0.0;
}

// The placement of a WAD goes before the player's choice.
fn sky_is_stretched() -> bool {
    return camera.lighting.w == SKY_STRETCHED && !sky_is_defined();
}

// Sky row along a world-space direction: negative above row 0. Mirrors
// `sky_row` and, for a stretched sky, `stretched_sky_row` in shading.rs; a
// Dynamic sky is lowered by `dynamic_sky_offset`.
fn sky_row(direction: vec3<f32>, edges: vec2<f32>) -> f32 {
    let slope = direction.y / sky_depth(direction);
    if sky_is_defined() {
        // Mirrors `defined_sky_texel` in shading.rs.
        return material.sky_layer.x
            - SKY_ROWS_PER_SLOPE * slope * material.sky_layer.z;
    }
    if camera.lighting.w == SKY_STRETCHED {
        return 0.5 * (edges.x + edges.y)
            - 0.5 * (edges.y - edges.x) * slope / camera.position.w;
    }
    let height = f32(textureDimensions(wall_texture).y);
    var horizon = 100.0;
    if material.projection.x >= PROJECT_TRANSFERRED {
        horizon = height - TRANSFERRED_SKY_ROWS_BELOW;
    } else if camera.lighting.w == SKY_DYNAMIC {
        horizon += max(height - 128.0, 0.0);
    }
    return horizon - camera.position.w * slope;
}

// Rows over which the sky fades into its caps. Mirrors
// `stretched_sky_fade_rows` in shading.rs for a stretched sky.
fn sky_fade_rows(edges: vec2<f32>) -> f32 {
    if sky_is_stretched() {
        let past_edge = 0.5 * (edges.y - edges.x) * abs(camera.forward.y)
            / camera.position.w;
        return min(past_edge, SKY_CAP_FADE_ROWS);
    }
    return SKY_CAP_FADE_ROWS;
}

// Depth along the level view direction, so a row is a screen row of
// a level view; kept positive for views pitched far up or down.
fn sky_depth(direction: vec3<f32>) -> f32 {
    return max(
        dot(direction.xz, camera.forward.xz),
        0.001 * length(direction),
    );
}

// Sky column along a world-space direction. With `sky_row`, mirrors
// `classic_sky_texel` in shading.rs, which documents the derivation.
fn sky_column(direction: vec3<f32>) -> f32 {
    // QUIRK: columns count counterclockwise, so the sky appears mirrored, as
    // in `R_DrawPlanes`.
    return atan2(-direction.z, direction.x) * (1024.0 / 6.2831853);
}

// Texture row shown at a sky row: the edge row beyond either edge.
// Mirrors `sky_texture_row` in shading.rs.
fn sky_texture_row(row: f32, edges: vec2<f32>) -> f32 {
    return clamp(row, edges.x, max(edges.y - 0.5, edges.x));
}

// Weight of the nearer edge's cap colour; mirrors `sky_cap_weight` in
// shading.rs.
fn sky_cap_weight(row: f32, edges: vec2<f32>) -> f32 {
    let inside = min(row - edges.x, edges.y - row);
    if !sky_is_stretched() {
        return 1.0 - clamp(inside * (1.0 / SKY_CAP_FADE_ROWS), 0.0, 1.0);
    }
    return 1.0 - clamp(inside / max(sky_fade_rows(edges), 0.001), 0.0, 1.0);
}

// Palette index of the sky in front, or -1 where the one behind it shows:
// at its transparent texels, those of index 0 and beyond its edges. `placed`
// are the offsets of a transferred sky, in columns and rows.
fn front_sky_index(direction: vec3<f32>, placed: vec2<f32>) -> i32 {
    let layer = material.front_layer;
    if layer.w == 0.0 {
        return -1;
    }
    let slope = direction.y / sky_depth(direction);
    var row = layer.x - SKY_ROWS_PER_SLOPE * slope * layer.z;
    let edges = material.front_edges;
    if row < edges.x || row >= edges.y {
        return -1;
    }
    let down = material.sky_moved.w + placed.y;
    if down != 0.0 {
        let rows = max(edges.y - edges.x, 1.0);
        let turns = (row - edges.x + down) / rows;
        row = edges.x + (turns - floor(turns)) * rows;
    }
    var column =
        sky_column(direction) * layer.y + material.sky_moved.z + placed.x;
    if material.projection.x == PROJECT_TRANSFERRED_UNMIRRORED {
        column = -column;
    }
    let size = vec2<f32>(textureDimensions(front_texture));
    column -= floor(column / size.x) * size.x;
    let at = min(vec2(column, row), size - 1.0);
    let texel = textureLoad(front_texture, vec2<i32>(at), 0).rg;
    let index = i32(texel.r * 255.0 + 0.5);
    return select(-1, index, texel.g >= 0.5 && index != 0);
}

// A true color under a colormap row, in linear light.
fn tinted(color: vec3<f32>, row: i32) -> vec3<f32> {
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

// A shaded texel and whether the texture covers it.
struct Shaded {
    color: vec4<f32>,
    covered: bool,
}

fn shade(input: VertexOutput) -> Shaded {
    let sky = input.light.y == SURFACE_SKY || material.projection.x != 0u;
    var uv = input.uv;
    var depth = input.depth;
    if input.projection_height != 0.0 {
        let ray_y = input.view_offset.y;
        var safe_ray_y = ray_y;
        if abs(ray_y) < 0.0001 {
            safe_ray_y = select(-0.0001, 0.0001, ray_y >= 0.0);
        }
        let t = clamp(input.projection_height / safe_ray_y, 0.0, 1.0);
        let projected = camera.position.xyz + input.view_offset * t;
        uv += projected.xz / PLANE_UNIT;
        depth = max(input.depth * t, 1.0);
    }
    if input.light.y == SURFACE_PLANE {
        // A texel for each map unit, whatever the size of the picture.
        let size = vec2<i32>(textureDimensions(wall_texture));
        let turn = input.plane_turn;
        let turned = vec2(
            uv.x * turn.x - uv.y * turn.y,
            uv.x * turn.y + uv.y * turn.x,
        );
        uv = turned * PLANE_UNIT / vec2<f32>(size) + vec2(
            repeated_scroll(input.plane_scroll.x, size.x),
            repeated_scroll(input.plane_scroll.y, size.y),
        );
    }
    var front_index = -1;
    var cap_weight = 0.0;
    var cap_index = i32(material.top.r);
    if sky {
        let edges = vec2(material.top.a, material.bottom.a);
        let row = sky_row(input.view_offset, edges);
        var texel = vec2(
            sky_column(input.view_offset),
            sky_texture_row(row, edges),
        );
        var moved_down = 0.0;
        if sky_is_defined() {
            texel.x = texel.x * material.sky_layer.y + material.sky_moved.x;
            moved_down = material.sky_moved.y;
        }
        let transferred = material.projection.x >= PROJECT_TRANSFERRED;
        let placed = transferred && input.light.y == SURFACE_SKY;
        var offsets = vec2(0.0);
        if placed {
            // Mirrors `transferred_sky_texel` in shading.rs.
            offsets = vec2(
                input.uv.x / TRANSFERRED_SKY_OFFSET_PER_COLUMN,
                input.uv.y,
            );
            texel.x += offsets.x;
            moved_down += offsets.y;
        }
        front_index = front_sky_index(input.view_offset, offsets);
        if placed || moved_down != 0.0 {
            let rows = max(edges.y - edges.x, 1.0);
            let turns = (texel.y - edges.x + moved_down) / rows;
            texel.y = edges.x + (turns - floor(turns)) * rows;
        }
        if transferred {
            if material.projection.x == PROJECT_TRANSFERRED_UNMIRRORED {
                texel.x = -texel.x;
            }
        }
        uv = texel / vec2<f32>(textureDimensions(wall_texture));
        cap_weight = sky_cap_weight(row, edges);
        if row > 0.5 * (edges.x + edges.y) {
            cap_index = i32(material.bottom.r);
        }
    }
    // Red is the palette index and green the coverage of the texel.
    let texel = textureSample(wall_texture, wall_sampler, uv);
    var covered = texel.g >= 0.5 || cap_weight >= 1.0;
    var index = i32(texel.r * 255.0 + 0.5);
    if front_index >= 0 {
        index = front_index;
        covered = true;
        cap_weight = 0.0;
    }
    // The sky is always drawn at full brightness.
    var row = 0;
    if !sky {
        row = input.light.z
            + colormap_row(input.light.x, input.light.y, depth);
    }
    if camera.lighting.y >= 0 && (!sky || camera.lighting.z != 0) {
        row = camera.lighting.y;
    }
    var color = textureLoad(colormap, vec2(index, row), 0).rgb;
    if material.projection.y != 0u && front_index < 0 {
        let own = textureSampleLevel(true_colors, wall_sampler, uv, 0.0);
        if own.a >= 0.5 {
            color = tinted(own.rgb, row);
        }
    }
    if cap_weight <= 0.0 {
        return Shaded(vec4(color, 1.0), covered);
    }
    let cap = textureLoad(colormap, vec2(cap_index, row), 0).rgb;
    return Shaded(vec4(mix(color, cap, cap_weight), 1.0), covered);
}

// Opaque materials cover every texel. Their entry points never discard, so
// the GPU can reject hidden fragments before shading them.
@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return shade(input).color;
}

// Masked materials have transparent texels, which are discarded.
@fragment
fn fragment_masked(input: VertexOutput) -> @location(0) vec4<f32> {
    let shaded = shade(input);
    if !shaded.covered || any(input.step_sides < vec2(0.0)) {
        discard;
    }
    return shaded.color;
}

// As masked ones. Blended by adding the scene times one minus alpha.
@fragment
fn fragment_translucent(input: VertexOutput) -> @location(0) vec4<f32> {
    let shaded = shade(input);
    if !shaded.covered || any(input.step_sides < vec2(0.0)) {
        discard;
    }
    let shares = material.shares;
    return vec4(shaded.color.rgb * shares.x, 1.0 - shares.y);
}

// Used on frames that sample visibility: also records the surface ID.
@fragment
fn fragment_with_surface(input: VertexOutput) -> SurfaceOutput {
    return SurfaceOutput(shade(input).color, input.surface_id);
}

@fragment
fn fragment_masked_with_surface(input: VertexOutput) -> SurfaceOutput {
    let shaded = shade(input);
    if !shaded.covered || any(input.step_sides < vec2(0.0)) {
        discard;
    }
    return SurfaceOutput(shaded.color, input.surface_id);
}
