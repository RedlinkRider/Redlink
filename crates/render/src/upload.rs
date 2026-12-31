//! Data the renderer is given: scene geometry, materials and lighting,
//! automap lines and viewport-space pictures.

use redlink_resources::{SkyLayer, Translucency};

use crate::BlendOrder;

/// Renderer-facing textured scene vertex.
///
/// The horizontal position is fixed. The live height is read from the
/// scene's plane-height table, so moving sectors need no vertex re-upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// World-space position; `position[1]` is ignored at draw time.
    pub position: [f32; 3],
    /// Repeating normalized texture coordinates; `uv[1]` is used only
    /// without a [`TextureAnchor`].
    pub uv: [f32; 2],
    /// Plane-height table index giving the vertex height.
    pub height_plane: u32,
    /// Bound applied to the vertex height.
    pub height_limit: HeightLimit,
    /// Live vertical texture-coordinate pegging, if any.
    pub texture_anchor: Option<TextureAnchor>,
    /// Edge of a masked middle texture. When set, it decides the height and
    /// vertical texture coordinate; `height_plane`, `height_limit` and
    /// `texture_anchor` are ignored.
    pub masked: Option<MaskedEdge>,
    /// Sector-light table index shading the vertex.
    pub light_sector: u32,
    /// Sector-light table index of the first row of the vertex's own colormap,
    /// which replaces the view's unless that is fixed.
    pub colormap: Option<u32>,
    /// Classic light falloff of the surface.
    pub surface: SurfaceKind,
    /// Opaque ID reported by visible-surface sampling. The renderer does not
    /// interpret it; `u32::MAX` is reserved.
    pub surface_id: Option<u32>,
    /// How the texture scrolls, by an entry of the texture-scroll table.
    pub scroll: crate::mesh::TextureScroll,
}

/// Which classic light falloff a surface uses.
///
/// Classic Doom darkens walls running along the map X axis by one light
/// step and brightens walls along the Y axis by one, and fades planes
/// with distance by a slightly different table than walls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceKind {
    /// A wall along neither map axis.
    Wall,
    /// A wall along the map X axis, one light step darker.
    DarkWall,
    /// A wall along the map Y axis, one light step brighter.
    BrightWall,
    /// A floor or ceiling.
    Plane,
    /// Sky backdrop: sampled by view direction at full brightness. The light
    /// sector of such a vertex is unused. Its texture coordinates are the
    /// offsets, in texels, of a [`SkySource::Transferred`] sky, and
    /// unused by the map's.
    Sky,
}

/// Bound applied to a vertex height from another plane-height entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightLimit {
    /// Do not clamp the height.
    None,
    /// Upper bound from this plane index.
    AtMost(u32),
    /// Lower bound from this plane index.
    AtLeast(u32),
    /// Draws a floor only while it lies below this plane, or a ceiling above.
    Past(u32),
}

/// Edge of a texture hung once, without tiling, in the opening between two
/// sectors: from the higher floor to the lower ceiling.
///
/// The texture's top is `top_offset` above the lower ceiling, or above the
/// higher floor when `on_floor` is set. The edge is the texture's top, or
/// its bottom one texture height below, clamped into the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskedEdge {
    /// Plane-height table indices of the two sectors' floors; each
    /// ceiling is the next entry.
    pub floors: [u32; 2],
    /// Whether the texture is placed from the higher floor.
    pub on_floor: bool,
    /// Map units from the placing plane up to the texture's top.
    pub top_offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
    /// Whether this is the texture's bottom edge.
    pub bottom: bool,
    /// Whether both sides show the same floor flat and light, so equal
    /// floor heights leave the texture unclipped below.
    pub same_floor: bool,
    /// Whether both sides show the same ceiling flat and light, so equal
    /// ceiling heights leave the texture unclipped above.
    pub same_ceiling: bool,
    /// Whether the first floor's side has a lower texture; where it draws
    /// no lower wall, its own floor clips while the eye is above it.
    pub lower_texture: bool,
    /// Whether the first floor's side has an upper texture; where it draws
    /// no upper wall, its own ceiling clips while the eye is below it.
    pub upper_texture: bool,
    /// Whether the first floor's side has a sky ceiling, which clips
    /// wherever the eye is.
    pub sky_ceiling: bool,
}

/// Vertical texture coordinate `(height[plane] + offset - y) / texture_height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureAnchor {
    /// Plane-height table index.
    pub plane: u32,
    /// Map-unit offset added to the anchor plane height.
    pub offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
}

/// How a material is projected as sky. The default is no sky.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyProjection<'a> {
    /// Which surfaces show it as sky, and as whose.
    pub source: SkySource,
    /// How a WAD lays the texture on the sky, by [`defined_sky_texel`]. It
    /// counts in every sky mode and wherever the texture is a sky.
    ///
    /// [`defined_sky_texel`]: crate::defined_sky_texel
    pub layer: Option<SkyLayer>,
    /// The sky in front of one with a [`layer`](Self::layer). It moves with
    /// it where a line moves the sky, and beside that by itself.
    pub front: Option<SkyFront<'a>>,
}

/// One of the pictures of a [`SceneMaterial`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialLayer {
    /// Its own texture.
    Texture,
    /// The [`SkyFront`].
    SkyFront,
}

/// A sky in front of another, which shows through its transparent texels and
/// those of palette index 0, and beyond its upper and lower edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyFront<'a> {
    /// How it is laid on the sky.
    pub layer: SkyLayer,
    /// Texture width in pixels.
    pub width: u32,
    /// Texture height in pixels.
    pub height: u32,
    /// As in [`SceneMaterial::texels`].
    pub texels: &'a [u8],
}

/// Which surfaces show a material as sky, and as whose.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SkySource {
    /// It isn't, but for surfaces of [`SurfaceKind::Sky`], which show it as
    /// the map's sky.
    #[default]
    None,
    /// As the map's sky on every surface.
    Map,
    /// As the sky of some sectors, by [`transferred_sky_texel`], with the
    /// offsets and the scrolling of the vertices of [`SurfaceKind::Sky`].
    ///
    /// [`transferred_sky_texel`]: crate::transferred_sky_texel
    Transferred {
        /// Whether it appears mirrored, as the map's sky does.
        mirrored: bool,
    },
}

/// Texture supplied during scene upload.
#[derive(Clone, Copy, Debug)]
pub struct SceneMaterial<'a> {
    /// Texture width in pixels.
    pub width: u32,
    /// Texture height in pixels.
    pub height: u32,
    /// Two bytes per texel, row-major: the palette index, then coverage
    /// (0 is transparent, 255 opaque).
    pub texels: &'a [u8],
    /// For a true color texture, a color per texel: sRGB, and 255 where it
    /// replaces that of the palette index, else 0. Light changes it as it
    /// changes the palette, as closely as one matrix per light row can.
    pub colors: Option<&'a [[u8; 4]]>,
    /// Width and height it is drawn at, for a picture of more detail that
    /// takes the place of one of that size. Otherwise that is its own.
    pub drawn_size: Option<[u32; 2]>,
    /// How this material is projected as sky, instead of by plane UVs.
    pub sky_projection: SkyProjection<'a>,
    /// Whether transparent texels are cut out; otherwise they show palette
    /// index 0.
    pub cut_out: bool,
    /// How the material mixes with what lies behind it, unless it is solid.
    /// Batches that mix are drawn after the solid world sprites, in the
    /// scene's [`SceneUpload::blend_order`].
    pub translucency: Option<Translucency>,
}

/// Number of palette entries, and so the width of a [`SceneColormap`].
pub const PALETTE_SIZE: u32 = 256;
/// Light rows classic shading selects from; a colormap needs at least these.
pub const LIGHT_ROWS: u32 = 32;

/// Lit palette: the colour of every palette index under every colormap.
#[derive(Clone, Copy, Debug)]
pub struct SceneColormap<'a> {
    /// Number of rows; row 0 is the brightest light level.
    pub rows: u32,
    /// Row-major RGBA8, [`PALETTE_SIZE`] texels per row.
    pub pixels: &'a [u8],
}

/// Borrowed CPU scene data for one upload.
#[derive(Clone, Copy, Debug)]
pub struct SceneUpload<'a> {
    /// Geometry indexed by the triangle list.
    pub vertices: &'a [SceneVertex],
    /// Three vertex indices per triangle.
    pub indices: &'a [u32],
    /// Textures in batch material index order.
    pub materials: &'a [SceneMaterial<'a>],
    /// Draw ranges referring to the index and material tables.
    pub batches: &'a [SceneBatch],
    /// Parts of batches culled by view, grouped by batch in batch order;
    /// the clusters of a batch tile it in index order. A batch without
    /// clusters is always drawn whole.
    pub clusters: &'a [SceneCluster],
    /// The batches whose material can be translucent. One that is missing is
    /// not drawn while it is.
    pub blend_order: &'a BlendOrder,
    /// `[floor, ceiling]` height of every sector, in sector order.
    pub plane_heights: &'a [f32],
    /// Light level of every sector, in sector order, and what else the
    /// vertices refer to.
    pub sector_lights: &'a [i32],
    /// Entries of the texture-scroll table the vertices refer to. All of them
    /// start at zero.
    pub scroll_count: usize,
    /// Light rows shared by the scene materials.
    pub colormap: SceneColormap<'a>,
}

/// Contiguous index range rendered with one material.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneBatch {
    /// Material index.
    pub material: usize,
    /// First index in the scene index buffer.
    pub first_index: u32,
    /// Number of indices to draw.
    pub index_count: u32,
}

/// Part of a batch with the horizontal world bounds of its vertices, which
/// view culling tests. A scene's clusters hold the triangles of one square
/// map cell each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneCluster {
    /// Index of the batch this cluster belongs to.
    pub batch: usize,
    /// First index in the scene index buffer.
    pub first_index: u32,
    /// Number of indices in this cluster.
    pub index_count: u32,
    /// Smallest world X and Z of the cluster's vertices.
    pub min: [f32; 2],
    /// Largest world X and Z of the cluster's vertices.
    pub max: [f32; 2],
}

/// One automap line in map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLine {
    /// Start position in map units.
    pub start: [f32; 2],
    /// End position in map units.
    pub end: [f32; 2],
    /// Color in the active palette.
    pub palette_index: u8,
}

/// Independently uploaded groups of map lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapLineSet {
    /// Level lines; upload only when their classification changes.
    Level,
    /// Small, frequently changing lines such as the player arrow.
    Markers,
}

/// An image drawn on the viewport-sized screen.
#[derive(Clone, Copy, Debug)]
pub struct ScreenImage<'a> {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// Two bytes per texel, row-major: the palette index, then coverage
    /// (below 128 is transparent).
    pub texels: &'a [u8],
    /// As in [`SceneMaterial::colors`]. Where [`ScreenShade::GoldTranslation`]
    /// changes the palette index, it replaces the color, too.
    pub colors: Option<&'a [[u8; 4]]>,
    /// As in [`SceneMaterial::drawn_size`].
    pub drawn_size: Option<[u32; 2]>,
}

/// One uploaded [`ScreenImage`] placed in viewport logical coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSprite {
    /// Index into the images passed to [`crate::Renderer::set_screen_images`].
    pub image: u32,
    /// Top-left corner in viewport logical units; may lie off screen.
    pub position: [f32; 2],
    /// Per-axis scale applied to the image's native texel dimensions. A
    /// negative horizontal scale mirrors the image leftward from `position`.
    pub scale: [f32; 2],
    /// How the image is coloured.
    pub shade: ScreenShade,
    /// Clipped to the centred 320 by 200 page frame, as a page that
    /// scrolls or tiles past its edges is.
    pub framed: bool,
    /// The part of the image that shows, if not all of it: how far from its
    /// left and top it starts, then its width and height. `position` is the
    /// corner of this part, and what lies beyond the image stays empty.
    pub part: Option<[u32; 4]>,
}

/// How a screen image is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ScreenShade {
    /// The plain palette, as for the status bar and menus.
    #[default]
    Plain,
    /// A colormap row of the lit palette rows uploaded after the plain
    /// palette, as for the weapon.
    Colormap(u32),
    /// As `Colormap` with this row, mixed with what is behind it, as for a
    /// weapon whose frame says so. Source: ID24's `Tranmap`.
    Translucent(u32, Translucency),
    /// As `Plain`, mixed with what is behind it, as for a status bar that
    /// lets the view through.
    PlainTranslucent(Translucency),
    /// Translate the Doom font red shades into the plain palette’s gold shades.
    GoldTranslation,
    /// Fuzz over the scene, as for an invisible player's weapon; plain
    /// where the surface cannot be copied.
    Fuzz,
    /// No image, but the [`SmallMap`], in a rectangle whose width and height
    /// are the scale of the sprite.
    SmallMap,
}

/// The lines of the map as a [`ScreenSprite`] with [`ScreenShade::SmallMap`]
/// shows them, while the scene shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmallMap {
    /// The place in the middle, in map units.
    pub center: [f32; 2],
    /// How many map units it shows from its left to its right.
    pub units_across: f32,
    /// How thick lines are, in heights of the surface.
    pub line_width: f32,
    /// How much black covers what lies behind it, from 0 to 1.
    pub darkness: f32,
}

/// A blended colour wash drawn over the rendered frame before screen sprites.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenFlash {
    /// Linear RGB colour components in the `0..=1` range.
    pub color: [f32; 3],
    /// Blend opacity in the `0..=1` range; zero disables the effect.
    pub strength: f32,
}

/// A palette-indexed picture uploaded for world-space sprite rendering.
#[derive(Clone, Copy, Debug)]
pub struct WorldSpriteImage<'a> {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// Doom origin offsets from the picture's top-left corner.
    pub offset: [i32; 2],
    /// Two bytes per texel: palette index then coverage.
    pub texels: &'a [u8],
    /// As in [`SceneMaterial::colors`].
    pub colors: Option<&'a [[u8; 4]]>,
    /// As in [`SceneMaterial::drawn_size`].
    pub drawn_size: Option<[u32; 2]>,
}

/// One view-facing, floor-anchored map sprite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldSprite {
    /// Index into the images passed to `Renderer::set_world_sprite_images`.
    pub image: u32,
    /// Map-space anchor `(x, height, -y)` at the sprite's Doom origin.
    pub position: [f32; 3],
    /// Containing sector's floor; sprite texels below it are clipped.
    pub floor_height: f32,
    /// Sector light level applied to the sprite.
    pub light_level: i32,
    /// First row of the sprite's colormap, which is not used while the view's
    /// is fixed. The game's own colormap starts at 0.
    pub colormap: u32,
    /// Drawn as fuzz, a darkened, shifted copy of what is behind it, as the
    /// spectre is. Source: `MF_SHADOW`.
    pub fuzz: bool,
    /// How it mixes with what is behind it, unless it is solid or drawn as
    /// fuzz. Source: Boom's `MF_TRANSLUCENT`.
    pub translucency: Option<Translucency>,
}

/// How the map is viewed. Lengths are in frame heights, so the view does not
/// depend on the output resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    /// Map point at the frame centre.
    pub center: [f32; 2],
    /// Frame heights per map unit.
    pub scale: f32,
    /// Line thickness in frame heights; at least one pixel is drawn.
    pub line_width: f32,
    /// Background index in the view palette.
    pub background_index: u8,
    /// A square grid drawn beneath the lines, when set.
    pub grid: Option<MapGrid>,
}

/// A square map grid with lines as thick as map lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapGrid {
    /// A map point that grid lines pass through.
    pub origin: [f32; 2],
    /// Distance between grid lines in map units.
    pub spacing: f32,
    /// Line index in the view palette.
    pub palette_index: u8,
}
