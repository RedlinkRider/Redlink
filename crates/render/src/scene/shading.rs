//! The light and sky formulas of the scene shader, for the CPU. The tests
//! check `scene.wgsl` against them.

use redlink_resources::SkyLayer;

use crate::SurfaceKind;

/// Colormap row classic Doom draws a surface with: 0 is the brightest of
/// [`crate::LIGHT_ROWS`]. This is the reference for `colormap_row` in the shader.
///
/// `depth` is the distance along the view direction in map units. Classic
/// rendering turns a sector light level into one of 16 light steps, each
/// starting four rows darker than the next, and brightens nearby surfaces.
/// A wall brightens by half its projection scale index (`2560 / depth`,
/// at most 47); a plane by half of `160 / (band + 1)`, where a band is 16
/// map units of depth, at most 127 bands. Both are the classic lookup
/// tables for an unscaled 320-pixel-wide view, so shading does not depend
/// on the window size or field of view.
///
/// ```
/// use redlink_render::{SurfaceKind, classic_colormap_row};
///
/// let row = |light, depth| classic_colormap_row(light, 0, SurfaceKind::Wall, depth);
/// assert_eq!(row(255, 64.0), 0);
/// assert_eq!(row(0, 4096.0), 31);
/// assert!(row(128, 64.0) < row(128, 1024.0)); // Darker farther away.
/// ```
#[must_use]
pub fn classic_colormap_row(
    light_level: i32,
    extra_light: i32,
    surface: SurfaceKind,
    depth: f32,
) -> u32 {
    let contrast = match surface {
        SurfaceKind::Sky => return 0,
        SurfaceKind::DarkWall => -1,
        SurfaceKind::BrightWall => 1,
        SurfaceKind::Wall | SurfaceKind::Plane => 0,
    };
    let step = (light_level >> 4)
        .saturating_add(extra_light)
        .saturating_add(contrast)
        .clamp(0, 15);
    let start = (15 - step) * 4;
    let fade = if surface == SurfaceKind::Plane {
        let band = ((depth.max(0.0) / 16.0) as i32).min(127);
        (160 / (band + 1)) / 2
    } else {
        ((2560.0 / depth.max(1.0)) as i32).min(47) / 2
    };
    u32::try_from((start - fade).clamp(0, 31)).unwrap_or(0)
}

/// Sky texel `[column, row]` classic Doom shows along a world-space
/// direction (map X, height, negative map Y), before holding at the
/// sky's edges (see [`sky_texture_row`]). This is the reference for
/// `sky_column` and `sky_row` in the shader.
///
/// `forward` is the unit view direction projected on the ground, as map X
/// and negative map Y.
///
/// The classic sky is a backdrop, not geometry: its column depends only on
/// the view angle and its row only on the screen row. 1024 columns span a
/// full turn, counted counterclockwise from map east, so a 256-wide
/// texture repeats four times and appears mirrored, as in the original.
/// Row 100 lies on the horizon and row 0 on the top edge of a level view
/// in the classic full-height view. A
/// screen row of a level view is a constant slope against depth along
/// `forward`, not against distance, so rows advance uniformly with slope and are straight across
/// the screen.
///
/// The formulas of the other sky modes start from the same direction:
///
/// ```
/// use redlink_render::{SKY_CAP_FADE_ROWS, classic_sky_texel, sky_cap_weight};
/// use redlink_render::{sky_texture_row, stretched_sky_fade_rows, stretched_sky_row};
///
/// // Level and eastward: the horizon, at the first column.
/// let (east, forward) = ([1.0, 0.0, 0.0], [1.0, 0.0]);
/// assert_eq!(classic_sky_texel(east, forward), [0.0, 100.0]);
///
/// // Far below the sky its last row is held, under the full cap colour.
/// let edges = [0.0, 128.0];
/// assert_eq!(sky_texture_row(500.0, edges), 127.5);
/// assert_eq!(sky_cap_weight(500.0, edges, SKY_CAP_FADE_ROWS), 1.0);
/// assert_eq!(sky_cap_weight(64.0, edges, SKY_CAP_FADE_ROWS), 0.0);
///
/// // Stretched, the sky's middle row lies on the horizon, and a level view
/// // shows no cap.
/// assert_eq!(stretched_sky_row(east, forward, edges, 0.75), 64.0);
/// assert_eq!(stretched_sky_fade_rows(0.0, edges, 0.75), 0.0);
/// ```
#[must_use]
pub fn classic_sky_texel(direction: [f32; 3], forward: [f32; 2]) -> [f32; 2] {
    let [x, _, z] = direction;
    // QUIRK: columns count counterclockwise, so the sky appears mirrored, as
    // in `R_DrawPlanes`.
    let column = (-z).atan2(x) * (1024.0 / std::f32::consts::TAU);
    [column, sky_row(direction, forward)]
}

/// Rows by which Helion's Dynamic sky mode lowers the horizon in a sky
/// texture `texture_height` rows tall, to add to the row of
/// [`classic_sky_texel`]: its bottom 128 rows then lie where a classic sky
/// does, and the rows above them show higher up. Skies up to 128 rows tall do
/// not move. This is the reference for `sky_row` in the shader.
///
/// ```
/// use redlink_render::dynamic_sky_offset;
///
/// assert_eq!(dynamic_sky_offset(128), 0.0);
/// assert_eq!(dynamic_sky_offset(240), 112.0);
/// ```
#[must_use]
pub fn dynamic_sky_offset(texture_height: u32) -> f32 {
    texture_height.saturating_sub(CLASSIC_SKY_ROWS) as f32
}

/// Rows from the horizon to the bottom of a sky that a line transfers. Must
/// match `scene.wgsl`. Source: the `- 28*FRACUNIT` in MBF's `R_DrawPlanes`.
const TRANSFERRED_SKY_ROWS_BELOW: f32 = 28.0;
/// Horizontal offset, in texels, that turns such a sky by one column. Must
/// match `scene.wgsl`. Source: MBF adds the offset to the view angle, whose
/// upper 10 bits are the column.
const TRANSFERRED_SKY_OFFSET_PER_COLUMN: f32 = 64.0;

/// Sky texel `[column, row]` that MBF's lines 271 and 272 show along a
/// direction, for a texture `texture_height` rows tall and the `offsets` of
/// the line's front side with what has scrolled. Direction and `forward` are
/// those of [`classic_sky_texel`]. This is the reference for the transferred
/// case of `sky_column`, `sky_row` and `shade` in the shader.
///
/// The texture's bottom lies 28 rows below the horizon, so a tall one shows
/// its bottom rows as [`dynamic_sky_offset`] places them, in either mode. It
/// appears `mirrored` as the map's sky by line 272, and as it is by 271. The
/// vertical offset moves the texture within the sky's edges, round and round;
/// the caps stay.
///
/// ```
/// use redlink_render::transferred_sky_texel;
///
/// let (east, forward) = ([1.0, 0.0, 0.0], [1.0, 0.0]);
/// let texel = |offsets, mirrored| {
///     transferred_sky_texel(east, forward, 256, offsets, mirrored)
/// };
/// assert_eq!(texel([0.0, 0.0], true), [0.0, 228.0]);
/// assert_eq!(texel([128.0, -8.0], true), [2.0, 220.0]);
/// assert_eq!(texel([128.0, -8.0], false), [-2.0, 220.0]);
/// ```
#[must_use]
pub fn transferred_sky_texel(
    direction: [f32; 3],
    forward: [f32; 2],
    texture_height: u32,
    [across, up]: [f32; 2],
    mirrored: bool,
) -> [f32; 2] {
    let [column, row] = classic_sky_texel(direction, forward);
    let column = column + across / TRANSFERRED_SKY_OFFSET_PER_COLUMN;
    let horizon = texture_height as f32 - TRANSFERRED_SKY_ROWS_BELOW;
    [if mirrored { column } else { -column }, row - 100.0 + horizon + up]
}

/// Sky texel `[column, row]` of a sky that a WAD lays as `layer` says,
/// `seconds` into the level, before holding at the sky's edges. Direction and
/// `forward` are those of [`classic_sky_texel`]. This is the reference for
/// the defined case of `sky_row` and `shade` in the shader.
///
/// Scrolling down moves the texture within the sky's edges, round and round;
/// the caps stay. Source: ID24's `SKYDEFS`.
///
/// ```
/// use redlink_render::defined_sky_texel;
/// use redlink_resources::{LumpName, SkyLayer};
///
/// let texture = LumpName::parse("CLOUDS")?;
/// let layer = SkyLayer { texture, mid: 120.0, scroll: [4.0, -1.0], scale: [2.0, 1.25] };
/// let (east, forward) = ([1.0, 0.0, 0.0], [1.0, 0.0]);
/// assert_eq!(defined_sky_texel(east, forward, &layer, 0.0), [0.0, 120.0]);
/// assert_eq!(defined_sky_texel(east, forward, &layer, 3.0), [12.0, 117.0]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn defined_sky_texel(
    direction: [f32; 3],
    forward: [f32; 2],
    layer: &SkyLayer,
    seconds: f32,
) -> [f32; 2] {
    let [column, row] = classic_sky_texel(direction, forward);
    let [across, down] = layer.scroll.map(|speed| speed * seconds);
    let [wide, tall] = layer.scale;
    [column / wide + across, layer.mid + (row - 100.0) / tall + down]
}

/// Sky row along `direction` when the sky is stretched to the view's height:
/// the whole sky, texture rows `edges[0]` to `edges[1]`, spans a level view
/// whose half height has the view slope `half_height`. This is the reference
/// for the stretched case of `sky_row` in the shader.
/// See the [example](classic_sky_texel).
#[must_use]
pub fn stretched_sky_row(
    direction: [f32; 3],
    forward: [f32; 2],
    edges: [f32; 2],
    half_height: f32,
) -> f32 {
    let [top, bottom] = edges;
    let slope = direction[1] / sky_depth(direction, forward);
    0.5 * (top + bottom) - 0.5 * (bottom - top) * slope / half_height
}

/// Rows over which a stretched sky fades into its caps, for a view pitched by
/// the slope `pitch`. A level view shows the sky up to both edges, so nothing
/// fades; the fade grows with the rows of cap the pitch brings into view, up to
/// [`SKY_CAP_FADE_ROWS`]. See the [example](classic_sky_texel).
#[must_use]
pub fn stretched_sky_fade_rows(
    pitch: f32,
    edges: [f32; 2],
    half_height: f32,
) -> f32 {
    let past_edge = 0.5 * (edges[1] - edges[0]) * pitch.abs() / half_height;
    past_edge.min(SKY_CAP_FADE_ROWS)
}

/// Texture row shown at sky `row`, for a sky spanning texture rows
/// `edges[0]` to just before `edges[1]`. This is the
/// reference for `sky_texture_row` in the shader.
///
/// The original could not look past the sky's edges. Beyond them the edge row
/// is held, under that edge's cap colour (see [`sky_cap_weight`]).
/// See the [example](classic_sky_texel).
#[must_use]
pub fn sky_texture_row(row: f32, edges: [f32; 2]) -> f32 {
    let [top, bottom] = edges;
    row.clamp(top, (bottom - 0.5).max(top))
}

/// Texture rows inside each edge of the sky over which it fades into that
/// edge's cap colour; must match `SKY_CAP_FADE_ROWS` in `scene.wgsl`. Helion
/// blends over the same share of a classic 128-row sky.
pub const SKY_CAP_FADE_ROWS: f32 = 28.0;

/// Weight of an edge's cap colour at sky `row`, for a sky spanning texture
/// rows `edges[0]` to just before `edges[1]`. This is the reference for
/// `sky_cap_weight` in the shader.
///
/// The weight is 0 farther than `fade_rows` rows inside both edges, rises
/// linearly to 1 at the nearer edge and stays 1 beyond it, as in Helion. Rows
/// advance without bound toward the zenith and the nadir, so the caps fill a
/// view pitched far up or down. See the [example](classic_sky_texel).
#[must_use]
pub fn sky_cap_weight(row: f32, edges: [f32; 2], fade_rows: f32) -> f32 {
    let inside = (row - edges[0]).min(edges[1] - row);
    1.0 - (inside / fade_rows.max(0.001)).clamp(0.0, 1.0)
}

/// Sky row along a direction: negative above row 0.
fn sky_row(direction: [f32; 3], forward: [f32; 2]) -> f32 {
    100.0 - sky_rows_per_slope() * direction[1] / sky_depth(direction, forward)
}

/// Depth of `direction` along the level view direction, kept positive.
fn sky_depth(direction: [f32; 3], forward: [f32; 2]) -> f32 {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    (x * forward[0] + z * forward[1]).max(0.001 * length)
}

/// Height of a classic sky texture.
const CLASSIC_SKY_ROWS: u32 = 128;

/// View slope of the top edge of the original's full-height view: 100 rows
/// above the horizon on its 160-column projection. The sky's 100 rows above
/// the horizon fill it at any field of view, because the sky is fixed to the
/// world.
pub(super) const SKY_TOP_SLOPE: f32 = 100.0 / 160.0;

/// Sky rows per unit of view slope.
pub(super) fn sky_rows_per_slope() -> f32 {
    100.0 / SKY_TOP_SLOPE
}
