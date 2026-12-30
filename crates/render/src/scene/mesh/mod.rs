//! CPU construction of a renderable mesh from decoded map geometry.

mod animation;
mod buffers;
mod deep_water;
mod faced_sides;
mod grouping;
mod leaves;
mod line_grid;
mod masked_order;
mod owner;
mod partitions;
mod pictures;
mod planes;
mod polygon;
mod seams;
mod sector_lines;
mod sky;
mod switches;
mod translucent;
mod walls;

pub use animation::{AnimatedRange, SceneAnimation};
use buffers::{MeshBuffers, QUAD_INDICES};
use deep_water::DeepWater;
pub use deep_water::WaterView;
use faced_sides::faced_sides;
pub use owner::SurfaceOwner;
pub(crate) use pictures::Pictures;
use planes::append_planes;
use sky::{
    MappedSkies, OwnSky, SKY_FLAT, Sky, own_skies, sky_group_tops, sky_texture,
    spread_map_sky,
};
pub use switches::SceneSwitch;
use switches::isolate_batches;
use translucent::{SidePiece, blend_order, blended_batches, side_pieces};
use walls::{PendingSwitch, WallEnds, WallLine, WallSide, append_line_walls};

/// Texels along each side of a flat. Must match `scene.wgsl`.
const FLAT_SIZE: u16 = 64;

use crate::BlendOrder;
pub use crate::upload::{SceneBatch, SceneCluster, SurfaceKind};

/// Which textures animate and which are switches in a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRules {
    /// Animated ranges of wall textures and flats.
    pub animations: Vec<AnimatedRange>,
    /// Switch texture pairs, in the order a press searches them.
    pub switches: Vec<[LumpName; 2]>,
}

impl TextureRules {
    /// The animated ranges and switch pairs built into classic Doom.
    /// See the [example](MapScene).
    #[must_use]
    pub fn classic() -> Self {
        Self {
            animations: animation::classic_ranges(),
            switches: classic_switch_pairs(),
        }
    }

    /// The given switch pairs, and the classic animated ranges unless
    /// `animated` replaces them. `redlink_resources::ResourceStore` decodes
    /// both. See the [example](MapScene).
    #[must_use]
    pub fn with_definitions(
        animated: Option<&[AnimatedDefinition]>,
        switches: Vec<[LumpName; 2]>,
    ) -> Self {
        let mut rules = Self { switches, ..Self::classic() };
        if let Some(animated) = animated {
            rules.animations = animated
                .iter()
                .map(|definition| AnimatedRange {
                    kind: if definition.wall_texture {
                        SceneMaterialKind::Wall
                    } else {
                        SceneMaterialKind::Flat
                    },
                    first: definition.first,
                    last: definition.last,
                    seconds_per_frame: f64::from(definition.tics) / 35.0,
                })
                .collect();
        }
        rules
    }
}

use glam::Vec3;
use redlink_resources::{
    AnimatedDefinition, DecodedMap, FlatCatalog, LumpName, MapFormat,
    MapSector, MapSidedef, MapVertex, WallTextureCatalog, classic_switch_pairs,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use thiserror::Error;

/// A horizontal surface of a sector.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PlaneKind {
    /// Floor plane of the sector.
    Floor,
    /// Ceiling plane of the sector.
    Ceiling,
}

/// One sector plane whose live height is supplied at render time.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ScenePlane {
    /// Sector index in decoded map order.
    pub sector: usize,
    /// Floor or ceiling represented by this plane.
    pub kind: PlaneKind,
}

impl ScenePlane {
    /// Index into a plane-height table holding `[floor, ceiling]` for every
    /// sector in sector order, as written by
    /// `redlink_engine::SectorMovers::interpolated_plane_heights`.
    /// See the [example](MapScene).
    #[must_use]
    pub const fn height_index(self) -> usize {
        self.sector * 2
            + match self.kind {
                PlaneKind::Floor => 0,
                PlaneKind::Ceiling => 1,
            }
    }

    const fn floor(sector: usize) -> Self {
        Self { sector, kind: PlaneKind::Floor }
    }

    const fn ceiling(sector: usize) -> Self {
        Self { sector, kind: PlaneKind::Ceiling }
    }
}

/// Bound applied to a vertex height so a wall span never inverts when
/// adjacent sectors move past each other.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightLimit {
    /// Do not clamp the vertex height.
    None,
    /// Clamp the height to no more than the referenced plane.
    AtMost(ScenePlane),
    /// Clamp the height to no less than the referenced plane.
    AtLeast(ScenePlane),
    /// Draws a floor only while it lies below this plane, or a ceiling above.
    Past(ScenePlane),
}

/// How a vertex height follows sector planes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexHeight {
    /// Plane supplying the vertex height.
    pub plane: ScenePlane,
    /// Additional bound applied to the height.
    pub limit: HeightLimit,
}

/// Plane that pegs a wall's vertical texture coordinate.
///
/// The live coordinate is `(anchor height + offset - vertex height) /
/// texture_height`, so a texture pegged to a moving plane moves with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureAnchor {
    /// Plane used to anchor the wall texture.
    pub plane: ScenePlane,
    /// Constant map-unit offset added to the anchor plane height.
    pub offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
}

/// Sector whose live light level shades a vertex, and how it fades.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexLight {
    /// Sector index in decoded map order.
    pub sector: usize,
    /// The row of the light table that holds the first row of the sector's own
    /// colormap, if sectors of the map can have one.
    pub colormap: Option<usize>,
    /// Surface type selecting the classic light falloff.
    pub surface: SurfaceKind,
}

/// Edge of a masked middle texture: a texture drawn once, without tiling,
/// in the opening of a two-sided line, between the higher floor and the
/// lower ceiling of its two sectors.
///
/// The texture's top is `top_offset` above the lower ceiling, or above the
/// higher floor when `on_floor` is set (classic lower-unpegged lines). The
/// edge is the texture's top, or its bottom one texture height below,
/// clamped into the opening, so a closed opening collapses the texture.
/// A floor or ceiling that looks the same on both sides at the same height
/// does not clip, as the original marks no plane there: a self-referencing
/// sector's texture hangs its full height. A side that draws no lower wall
/// clips the texture by its own floor, and only while the eye is above
/// that floor; likewise a side without an upper wall, its own ceiling and
/// an eye below it or a sky ceiling. Source: `R_StoreWallRange`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskedEdge {
    /// Sector indices of the line's two sides, in decoded map order.
    pub sectors: [usize; 2],
    /// Whether the texture is placed from the higher floor.
    pub on_floor: bool,
    /// Map units from the placing plane up to the texture's top.
    pub top_offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
    /// Whether this is the texture's bottom edge.
    pub bottom: bool,
    /// Whether both sides show the same floor flat and light.
    pub same_floor: bool,
    /// Whether both sides show the same ceiling flat and light.
    pub same_ceiling: bool,
    /// Whether the first sector's side has a lower texture.
    pub lower_texture: bool,
    /// Whether the first sector's side has an upper texture.
    pub upper_texture: bool,
    /// Whether the first sector's ceiling is sky.
    pub sky_ceiling: bool,
}

impl MaskedEdge {
    /// Live height of the edge and of the texture's unclamped top, from a
    /// plane-height table, seen from an eye at height `eye`.
    fn resolve(&self, heights: &[f32], eye: f32) -> Option<(f32, f32)> {
        self.resolve_with(
            |sector, kind| {
                heights.get(ScenePlane { sector, kind }.height_index()).copied()
            },
            Some(eye),
        )
    }

    /// Height of the edge and of the texture's unclamped top, from a
    /// lookup of plane heights. Without an eye height, a side's own planes
    /// never clip.
    fn resolve_with(
        &self,
        plane: impl Fn(usize, PlaneKind) -> Option<f32>,
        eye: Option<f32>,
    ) -> Option<(f32, f32)> {
        let [first, second] = self.sectors;
        let floors =
            [plane(first, PlaneKind::Floor)?, plane(second, PlaneKind::Floor)?];
        let ceilings = [
            plane(first, PlaneKind::Ceiling)?,
            plane(second, PlaneKind::Ceiling)?,
        ];
        let low = floors[0].max(floors[1]);
        let lowest_ceiling = ceilings[0].min(ceilings[1]);
        let high = lowest_ceiling.max(low);
        let top = if self.on_floor { low } else { high } + self.top_offset;
        let edge = if self.bottom { top - self.texture_height } else { top };
        let open = lowest_ceiling > low;
        let floor_clip = if open && self.same_floor && floors[0] == floors[1] {
            f32::NEG_INFINITY
        } else if open && !(self.lower_texture && floors[1] > floors[0]) {
            match eye {
                Some(eye) if eye > floors[0] => floors[0],
                _ => f32::NEG_INFINITY,
            }
        } else {
            low
        };
        let ceiling_clip =
            if open && self.same_ceiling && ceilings[0] == ceilings[1] {
                f32::INFINITY
            } else if open && !(self.upper_texture && ceilings[1] < ceilings[0])
            {
                match eye {
                    Some(eye) if eye < ceilings[0] || self.sky_ceiling => {
                        ceilings[0].max(floor_clip)
                    }
                    _ => f32::INFINITY,
                }
            } else {
                high
            };
        Some((edge.clamp(floor_clip, ceiling_clip), top))
    }
}

/// Something whose texture can scroll.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ScrollingSurface {
    /// The walls of a sidedef, by its index in the map.
    Side(usize),
    /// A floor or ceiling.
    Plane(ScenePlane),
}

/// Where a vertex finds how far its texture has scrolled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextureScroll {
    /// Entry of the table [`MapScene::texture_scrolls`] writes; `None` for a
    /// texture that never scrolls.
    pub entry: Option<u32>,
    /// Texture width in texels.
    pub texture_width: u16,
}

/// How a texture lies on its surface. See the [example](MapScene).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextureShift {
    /// Texels to add to the horizontal and vertical texture coordinates.
    pub offset: [f64; 2],
    /// The angle in radians by which the picture of a floor or ceiling is then
    /// turned counterclockwise about the map's origin. Other surfaces have 0.
    pub angle: f64,
}

/// One CPU-side vertex ready for renderer upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// Right-handed world position: map X, height, negative map Y. The
    /// height is resolved from the map's initial sector heights.
    pub position: Vec3,
    /// Repeating normalized texture coordinates at the initial heights.
    pub uv: [f32; 2],
    /// How the texture scrolls.
    pub scroll: TextureScroll,
    /// Sector planes the live vertex height follows.
    pub height: VertexHeight,
    /// Plane pegging the live vertical texture coordinate; `None` keeps
    /// `uv[1]` unchanged, as for world-aligned flats.
    pub texture_anchor: Option<TextureAnchor>,
    /// Edge of a masked middle texture. When set, it decides the live
    /// height and vertical texture coordinate; `height` and
    /// `texture_anchor` are unused.
    pub masked: Option<MaskedEdge>,
    /// Sector light and falloff shading this vertex.
    pub light: VertexLight,
    /// Map element the surface belongs to, for visible-surface reporting.
    pub owner: SurfaceOwner,
}

impl SceneVertex {
    /// Resolves the live height and vertical texture coordinate from a
    /// plane-height table, the eye height and the texels the texture has
    /// scrolled up. This is the reference for the renderer's shader. See the
    /// [example](MapScene).
    #[must_use]
    pub fn resolve(
        &self,
        heights: &[f32],
        eye: f32,
        scrolled: f32,
    ) -> Option<(f32, f32)> {
        if let Some(mut edge) = self.masked {
            // Hung only once, the texture itself moves.
            edge.top_offset += scrolled;
            let (y, top) = edge.resolve(heights, eye)?;
            return Some((y, (top - y) / edge.texture_height));
        }
        let height = |plane: ScenePlane| heights.get(plane.height_index());
        let mut y = *height(self.height.plane)?;
        match self.height.limit {
            HeightLimit::None | HeightLimit::Past(_) => {}
            HeightLimit::AtMost(plane) => y = y.min(*height(plane)?),
            HeightLimit::AtLeast(plane) => y = y.max(*height(plane)?),
        }
        let v = match self.texture_anchor {
            None => self.uv[1] + scrolled / f32::from(FLAT_SIZE),
            Some(anchor) => {
                (height(anchor.plane)? + anchor.offset + scrolled - y)
                    / anchor.texture_height
            }
        };
        Some((y, v))
    }
}

/// One wall material referenced by scene batches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneMaterial {
    /// Resolved classic texture name.
    pub name: LumpName,
    /// Resource namespace and mapping policy for this material.
    pub kind: SceneMaterialKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Resource kind and rendering role of a material.
pub enum SceneMaterialKind {
    /// A wall texture drawn solid: transparent texels show palette index 0,
    /// as the original's composed textures do, so walls never leave holes.
    Wall,
    /// A two-sided line's middle texture, whose transparent texels are cut
    /// out.
    MaskedWall,
    /// A middle texture that is translucent besides.
    TranslucentWall {
        /// The table of mixed colors that says how, if not the usual one.
        table: Option<LumpName>,
    },
    /// A floor or ceiling flat.
    Flat,
    /// A wall texture rendered with sky projection on a mutable floor.
    Sky,
    /// The wall texture that some sectors have as sky instead of the map's.
    TransferredSky {
        /// Whether it appears mirrored; see [`SkyTransfer::mirrored`].
        mirrored: bool,
    },
}

/// Where the sky of a sector comes from when it is not the map's.
/// See the [example](MapScene).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SkyTransfer {
    /// The sidedef whose upper texture is the sky. Its offsets and scrolling
    /// move the sky.
    pub sidedef: usize,
    /// Whether the texture appears mirrored, as the map's sky does.
    pub mirrored: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ScenePlaneBatch {
    plane: ScenePlane,
    batch: usize,
    /// The material of the sky that a line gives the plane's sector.
    own_sky: Option<usize>,
}

/// Renderable scene built from a validated map.
///
/// ```no_run
/// use std::collections::BTreeSet;
///
/// use redlink_render::mesh::{
///     PlaneKind, ScenePlane, ScrollingSurface, SurfaceTraits, TextureRules, TextureShift,
///     WaterView, build_map_scene,
/// };
/// use redlink_render::{SceneAssets, SceneSources};
/// use redlink_resources::{LumpName, ResourceStore};
///
/// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
/// let (palettes, palette) = store.decode_game_palettes()?;
/// let colormaps = store.decode_game_colormaps()?;
/// let flats = store.decode_flats()?;
/// let loaded = store.load_map(LumpName::parse("E1M1")?, &palette)?;
/// let (map, textures) = (&loaded.map, &loaded.textures);
///
/// // A map that only stands there: `redlink-engine` lists what moves,
/// // scrolls and changes in one that is played.
/// let mut rules = TextureRules::classic();
/// let first_floor = ScrollingSurface::Plane(ScenePlane { sector: 0, kind: PlaneKind::Floor });
/// let traits = SurfaceTraits { scrolling: BTreeSet::from([first_floor]), ..Default::default() };
/// let scene = build_map_scene(map, textures, &flats, &rules, &traits)?;
/// let sources = SceneSources {
///     textures, flats: &flats, palette: &palette, palettes: &palettes, colormaps: &colormaps,
///     resources: &store,
/// };
/// let assets = SceneAssets::decode(&scene, sources)?;
/// assert_eq!(assets.materials.len(), scene.materials.len());
/// assert!(scene.is_sky_flat(LumpName::parse("F_SKY1")?));
///
/// // The material of each batch ten seconds into the level.
/// let mut materials = Vec::new();
/// let flat = |plane: ScenePlane| {
///     let sector = map.sectors().nth(plane.sector)?;
///     match plane.kind {
///         PlaneKind::Floor => sector.floor_flat,
///         PlaneKind::Ceiling => sector.ceiling_flat,
///     }
/// };
/// let view = WaterView::Between;
/// scene.batch_materials(10.0, view, |_line| false, flat, &mut materials);
/// assert_eq!(materials.len(), scene.batches.len());
///
/// // Two things scroll the floor.
/// let mut scrolls = Vec::new();
/// let moved = [(first_floor, [1.0, 0.0]), (first_floor, [0.5, 2.0])];
/// scene.texture_scrolls(moved, view, &mut scrolls);
/// assert_eq!(scene.scroll_count(), 1);
/// assert_eq!(scrolls, [TextureShift { offset: [1.5, 2.0], angle: 0.0 }]);
///
/// // Where a vertex is, from the floor and ceiling height of each sector.
/// let mut heights: Vec<f32> = map
///     .sectors()
///     .flat_map(|sector| [sector.floor_height as f32, sector.ceiling_height as f32])
///     .collect();
/// // This map has no deep water, so the eye is in none and the tables stay.
/// let mut lights: Vec<i32> = map.sectors().map(|sector| sector.light_level).collect();
/// assert_eq!(scene.water_view(0, 41.0, &heights), view);
/// scene.add_deep_water(view, &mut heights, &mut lights);
/// assert_eq!(lights.len(), map.sectors().len());
/// // Nor do its lines color sectors.
/// scene.set_sector_colormaps(std::iter::repeat(34), &mut lights);
/// assert_eq!(lights.len(), map.sectors().len());
/// let vertex = scene.vertices.first().ok_or("empty scene")?;
/// println!("follows height {}", vertex.height.plane.height_index());
/// println!("height and texture row {:?}", vertex.resolve(&heights, 41.0, 0.0));
///
/// // An add-on WAD's `ANIMATED` list replaces the classic one.
/// let animated = [redlink_resources::AnimatedDefinition {
///     wall_texture: false,
///     first: LumpName::parse("NUKAGE1")?,
///     last: LumpName::parse("NUKAGE3")?,
///     tics: 8,
/// }];
/// rules = TextureRules::with_definitions(Some(&animated), rules.switches);
/// assert_eq!(rules.animations.len(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct MapScene {
    /// Wall vertices.
    pub vertices: Vec<SceneVertex>,
    /// Triangle indices into [`Self::vertices`].
    pub indices: Vec<u32>,
    /// Wall materials used by this scene.
    pub materials: Vec<SceneMaterial>,
    /// Contiguous material draw ranges.
    pub batches: Vec<SceneBatch>,
    /// Batches split by map cell for view culling, in index order.
    pub clusters: Vec<SceneCluster>,
    /// Classic animated ranges among [`Self::materials`].
    pub animations: Vec<SceneAnimation>,
    /// Surfaces whose texture a switch press exchanges.
    pub switches: Vec<SceneSwitch>,
    /// The order in which the batches of translucent textures blend.
    pub blend_order: BlendOrder,
    /// Vertex indices and far edges of view-dependent step planes.
    pub(crate) step_edges: Vec<(u32, [f32; 4])>,
    plane_batches: Vec<ScenePlaneBatch>,
    plane_materials: HashMap<LumpName, usize>,
    scroll_entries: BTreeMap<ScrollingSurface, u32>,
    placed: BTreeMap<ScenePlane, TextureShift>,
    deep_water: DeepWater,
    /// The sector at whose ceiling the sky over each sector with deep water is
    /// drawn, if it is under the sky.
    water_sky_tops: Vec<Option<usize>>,
    /// Whether the light table ends with the colormap of every sector.
    sector_colormaps: bool,
    /// Geometry-conversion counts useful for validating map coverage.
    pub diagnostics: SceneDiagnostics,
}

impl MapScene {
    /// Number of entries [`Self::texture_scrolls`] writes: one for each surface
    /// whose texture can scroll or that has a placement. See the [example](Self).
    #[must_use]
    pub fn scroll_count(&self) -> usize {
        self.scroll_entries.len()
    }

    /// Writes the table [`Renderer::set_texture_scrolls`] takes, from the
    /// texels to add to the horizontal and vertical texture coordinates of
    /// `surfaces`. A surface that comes several times gets the sum, one that
    /// is missing stands still, and one the scene doesn't know is ignored.
    /// They add to the offsets of [`SurfaceTraits::placed`].
    /// Deep water scrolls as `view` shows it. See the [example](Self).
    ///
    /// [`Renderer::set_texture_scrolls`]: crate::Renderer::set_texture_scrolls
    pub fn texture_scrolls(
        &self,
        surfaces: impl IntoIterator<Item = (ScrollingSurface, [f64; 2])>,
        view: WaterView,
        out: &mut Vec<TextureShift>,
    ) {
        out.clear();
        out.resize(self.scroll_entries.len(), TextureShift::default());
        for (&plane, &placed) in &self.placed {
            if let Some(shift) =
                self.shift_of(ScrollingSurface::Plane(plane), out)
            {
                *shift = placed;
            }
        }
        for (surface, [across, up]) in surfaces {
            if let Some(shift) = self.shift_of(surface, out) {
                shift.offset[0] += across;
                shift.offset[1] += up;
            }
        }
        self.scroll_deep_water(view, out);
    }

    /// Whether a plane with this flat shows a sky. See the [example](Self).
    #[must_use]
    pub fn is_sky_flat(&self, flat: LumpName) -> bool {
        self.deep_water.is_sky_flat(flat)
    }

    /// The entry of `surface` in `table`, one of [`Self::texture_scrolls`].
    fn shift_of<'a>(
        &self,
        surface: ScrollingSurface,
        table: &'a mut [TextureShift],
    ) -> Option<&'a mut TextureShift> {
        table.get_mut(*self.scroll_entries.get(&surface)? as usize)
    }

    /// Writes the material each batch shows `level_seconds` into the level, by
    /// batch index. Animated textures and flats advance, a switch surface whose
    /// line `switch_toggled` reports shows its other texture, a plane that can
    /// change shows the flat `flat` gives, deep water those that `view` shows,
    /// and every other batch keeps its own material. See the [example](Self).
    pub fn batch_materials(
        &self,
        level_seconds: f64,
        view: WaterView,
        switch_toggled: impl Fn(usize) -> bool,
        flat: impl Fn(ScenePlane) -> Option<LumpName>,
        out: &mut Vec<usize>,
    ) {
        let mut shown: Vec<usize> = (0..self.materials.len()).collect();
        for animation in &self.animations {
            animation.apply(level_seconds, &mut shown);
        }
        out.clear();
        out.extend(self.batches.iter().map(|batch| batch.material));
        for switch in &self.switches {
            if let Some(material) = out.get_mut(switch.batch)
                && switch_toggled(switch.line)
            {
                *material = switch.toggled_material;
            }
        }
        for changing in &self.plane_batches {
            if let Some(material) = out.get_mut(changing.batch)
                && let Some(name) =
                    self.deep_water.flat(changing.plane, view, &flat)
                && let Some(replacement) = changing
                    .own_sky
                    .filter(|_| name.as_str() == SKY_FLAT)
                    .or_else(|| self.plane_materials.get(&name).copied())
            {
                *material = replacement;
            }
        }
        for material in out.iter_mut() {
            *material = shown.get(*material).copied().unwrap_or(*material);
        }
    }
}

/// Integrity report for plane reconstruction, not a rendering-correctness score.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SceneDiagnostics {
    /// Number of subsectors in the decoded BSP.
    pub subsectors_total: usize,
    /// Number of closed seg chains found while reconstructing planes.
    pub closed_seg_chains: usize,
    /// Number of bounded BSP cells considered for plane reconstruction.
    pub bounded_bsp_cells: usize,
    /// Subsectors without planes, such as those wholly outside the map.
    pub rejected_bsp_cells: usize,
    /// Number of valid plane polygons reconstructed.
    pub valid_plane_polygons: usize,
    /// Number of invalid plane polygons rejected.
    pub invalid_plane_polygons: usize,
    /// Subsectors whose segs reference more than one sector; their planes
    /// use the first seg's sector.
    pub mixed_sector_subsectors: usize,
    /// Indices of subsectors whose BSP cells were rejected.
    pub rejected_bsp_cell_indices: Vec<usize>,
    /// Indices of subsectors with invalid plane polygons.
    pub invalid_plane_polygon_indices: Vec<usize>,
    /// Indices of subsectors containing mixed-sector segs.
    pub mixed_sector_subsector_indices: Vec<usize>,
}

/// Failure while converting decoded map data into a render scene.
#[derive(Debug, Error, PartialEq)]
pub enum SceneError {
    /// This proof-of-concept builder currently supports classic Doom maps.
    #[error("map format {0:?} is not supported by the scene builder")]
    UnsupportedMapFormat(MapFormat),
    /// A coordinate cannot be represented by the renderer's f32 world space.
    #[error(
        "map contains a non-finite or out-of-range {field} coordinate: {value}"
    )]
    InvalidCoordinate {
        /// Coordinate role.
        field: &'static str,
        /// Original map value.
        value: f64,
    },
    /// The generated mesh exceeds the renderer's u32 index range.
    #[error("map wall mesh has too many vertices")]
    TooManyVertices,
    /// A declared wall material is absent from the mounted texture catalog.
    #[error("wall texture {0} is not defined by the mounted resources")]
    MissingWallTexture(LumpName),
    /// A flat of the scene is absent from the mounted resources.
    #[error("flat {0} is not defined by the mounted resources")]
    MissingFlat(LumpName),
    /// No seg of a BSP leaf resolves to a sector.
    #[error("subsector {0} does not reference a usable sector")]
    InvalidSubsector(usize),
    /// COLORMAP has more rows than the renderer can index.
    #[error("COLORMAP has too many tables for the renderer")]
    TooManyColormaps,
}

/// What an engine knows about the surfaces of a map that its geometry doesn't
/// tell. The default is a map where nothing changes. See the
/// [example](MapScene).
#[derive(Clone, Debug, Default)]
pub struct SurfaceTraits {
    /// Sectors whose planes can move (see `redlink_engine::movable_sectors`).
    /// Spans bounded by them are kept even when they have no height at load
    /// time.
    pub moving: BTreeSet<usize>,
    /// Planes whose flat can change; only those follow
    /// [`MapScene::batch_materials`].
    pub changing_planes: BTreeSet<ScenePlane>,
    /// Surfaces whose texture can scroll; only those follow
    /// [`MapScene::texture_scrolls`].
    pub scrolling: BTreeSet<ScrollingSurface>,
    /// The floors and ceilings whose picture lies shifted or turned.
    pub placed: BTreeMap<ScenePlane, TextureShift>,
    /// The sector whose light each plane borrows, for the planes that are
    /// not in the light of their own.
    pub borrowed_lights: BTreeMap<ScenePlane, usize>,
    /// Whether lines can give sectors a colormap; only then does the mesh
    /// follow [`MapScene::set_sector_colormaps`].
    pub sector_colormaps: bool,
    /// Lines whose middle texture is translucent, by index, and the tables
    /// of mixed colors that say how, if not the usual one.
    pub translucent: BTreeMap<usize, Option<LumpName>>,
    /// The texture of the map's sky, if something other than the map's name
    /// chooses it. One that is not mounted leaves the choice to the name.
    pub sky_texture: Option<LumpName>,
    /// The sectors with a sky of their own.
    pub skies: BTreeMap<usize, SkyTransfer>,
    /// Flats that show a sky, besides `F_SKY1`, each with its texture. One
    /// that is not mounted leaves the flat as it is.
    pub sky_flats: BTreeMap<LumpName, LumpName>,
    /// The control sector of every sector with deep water, whose planes it
    /// shows; see [`WaterView`].
    pub deep_water: BTreeMap<usize, usize>,
}

/// What the walls and planes of a map are built from.
#[derive(Clone, Copy)]
struct SceneInputs<'a> {
    vertices: &'a [MapVertex],
    sidedefs: &'a [MapSidedef],
    sectors: &'a [MapSector],
    pictures: Pictures<'a>,
    sky: Option<Sky<'a>>,
    /// Sectors whose planes can move; their spans exist even when empty.
    moving: &'a BTreeSet<usize>,
    /// Planes whose flat can change.
    changing_planes: &'a BTreeSet<ScenePlane>,
    /// Table entry of each surface whose texture can scroll.
    scroll_entries: &'a BTreeMap<ScrollingSurface, u32>,
    /// Which sectors have deep water, and who lights each plane.
    deep_water: &'a DeepWater,
    /// Whether lines can give sectors a colormap.
    sector_colormaps: bool,
}

impl SceneInputs<'_> {
    fn scroll_entry(&self, surface: ScrollingSurface) -> Option<u32> {
        self.scroll_entries.get(&surface).copied()
    }

    /// The entry of the light table that `plane` is drawn in.
    fn light_sector(&self, plane: ScenePlane) -> usize {
        self.deep_water.light_row(plane)
    }

    /// The row of the light table with the colormap of `sector`.
    fn colormap_row(&self, sector: usize) -> Option<usize> {
        self.sector_colormaps.then(|| {
            self.deep_water.light_rows() + self.deep_water.of_map(sector)
        })
    }

    /// Whether the planes of one kind in two sectors are lit alike as the map
    /// starts, so that the original draws them as one. Source: `markfloor`
    /// and `markceiling` in `R_StoreWallRange`.
    fn lit_alike(&self, a: ScenePlane, b: ScenePlane) -> bool {
        let light = |plane: ScenePlane| {
            let sector = self.sectors.get(plane.sector);
            sector.map(|sector| sector.light_level)
        };
        light(a) == light(b)
            && self.deep_water.borrowed_light(a)
                == self.deep_water.borrowed_light(b)
    }

    fn plane_scroll(&self, plane: ScenePlane) -> TextureScroll {
        let entry = self.scroll_entry(ScrollingSurface::Plane(plane));
        TextureScroll { entry, texture_width: FLAT_SIZE }
    }

    /// The sky that `plane` shows instead of the map's.
    fn own_sky(&self, plane: ScenePlane) -> Option<&OwnSky> {
        self.sky?.own(plane)
    }

    /// The sky that a line gives `sector` instead of the map's.
    fn transferred_sky(&self, sector: usize) -> Option<&OwnSky> {
        self.sky?.transferred(sector)
    }
}

/// Builds the textured walls, floors, ceilings and sky of a map.
///
/// `rules` names the textures that animate and the switch pairs, and `traits`
/// what can move, change and scroll, which planes borrow their light, which
/// lines are translucent, and which sectors have a sky of their own or deep
/// water.
///
/// One-sided lines, and lines without the two-sided flag, produce a
/// floor-to-ceiling wall. Two-sided lines produce lower and upper spans only
/// where adjacent sector heights differ, preserving the opening between them.
/// Classic texture offsets and upper/lower pegging flags determine repeating UV
/// coordinates. A middle texture on a two-sided line is drawn once in the
/// opening. Planes whose flat is `F_SKY1` or one of
/// [`SurfaceTraits::sky_flats`], and upper spans between two such ceilings,
/// become sky surfaces.
/// See the [example](MapScene).
///
/// # Errors
///
/// Returns [`SceneError`] for a map that is not in Doom's format, or whose
/// coordinates, subsectors or number of vertices the scene cannot take.
/// Undefined wall textures and flats are no error: they count as none.
pub fn build_map_scene(
    map: &DecodedMap,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
    rules: &TextureRules,
    traits: &SurfaceTraits,
) -> Result<MapScene, SceneError> {
    if map.format() != MapFormat::Doom {
        return Err(SceneError::UnsupportedMapFormat(map.format()));
    }
    let pictures = Pictures { textures, flats };
    let vertices: Vec<_> = map.vertices().collect();
    let mut sidedefs: Vec<_> = map
        .sidedefs()
        .map(|side| without_undefined_textures(side, pictures))
        .collect();
    let mut sectors: Vec<_> = map.sectors().collect();
    let mut deep_water = DeepWater::new(
        &traits.deep_water,
        &traits.borrowed_lights,
        sectors.len(),
    );
    deep_water.add_seen_sectors(&mut sectors, &mut sidedefs);
    let mapped_skies =
        MappedSkies::take_from(&mut sectors, &traits.sky_flats, textures);
    deep_water.sky_flats = mapped_skies.flats.keys().copied().collect();
    let links: Vec<_> = map
        .linedefs()
        .filter_map(|line| {
            let sector =
                |side: Option<usize>| Some(sidedefs.get(side?)?.sector);
            Some((sector(line.front)?, sector(line.back)?))
        })
        .collect();
    let sky_tops =
        water_safe_sky_tops(&deep_water, &sectors, links.iter().copied());
    let placed = traits.placed.keys().copied().map(ScrollingSurface::Plane);
    let shifting = traits.scrolling.iter().copied().chain(placed).collect();
    let scroll_entries = scroll_entries(&shifting, &deep_water);
    let skies: BTreeMap<_, _> = traits
        .skies
        .iter()
        .map(|(&sector, &sky)| (deep_water.seen(sector), sky))
        .collect();
    let mut own_skies = own_skies(&skies, &sidedefs, textures, &scroll_entries);
    let texture = sky_texture(map.name(), traits.sky_texture, textures);
    if let Some(texture) = texture {
        spread_map_sky(&mut own_skies, texture, &sky_tops, &links);
    }
    let mut moving = traits.moving.clone();
    moving.extend(deep_water.seen_sectors());
    let mut changing_planes = traits.changing_planes.clone();
    changing_planes.extend(
        deep_water.seen_sectors().flat_map(|seen| {
            [ScenePlane::floor(seen), ScenePlane::ceiling(seen)]
        }),
    );
    let sky = texture.and_then(|texture| {
        let flat = LumpName::parse(SKY_FLAT).ok()?;
        let (tops, own, mapped) = (&sky_tops, &own_skies, &mapped_skies);
        Some(Sky { flat, texture, tops, own, mapped })
    });
    let inputs = SceneInputs {
        vertices: &vertices,
        sidedefs: &sidedefs,
        sectors: &sectors,
        pictures,
        sky,
        moving: &moving,
        changing_planes: &changing_planes,
        scroll_entries: &scroll_entries,
        deep_water: &deep_water,
        sector_colormaps: traits.sector_colormaps,
    };
    let mut mesh = MeshBuffers::default();
    let pieces = side_pieces(map, &vertices, &traits.translucent);
    let pending =
        append_walls(map, &inputs, rules, traits, &pieces, &mut mesh)?;
    let mut switches = isolate_switches(&pending, &mut mesh);
    let mut blended = blended_batches(&mesh);
    let diagnostics = append_planes(map, &inputs, &mut mesh)?;
    // Before the animations, which add frames only of materials in use.
    let plane_materials = add_plane_materials(&inputs, &mut mesh);
    let animations = animation::add_animations(
        &mut mesh.materials,
        pictures,
        &rules.animations,
    );
    seams::join_seams(
        &mut mesh.vertices,
        &mut mesh.indices,
        &mut mesh.batches,
    )?;
    // Seams can add vertices. Collect them before grouping merges batches.
    let mut step_edges = Vec::new();
    for (batch, edge) in mesh.step_edges {
        let Some(batch) = mesh.batches.get(batch) else { continue };
        let first = batch.first_index as usize;
        if let Some(indices) =
            mesh.indices.get(first..first + batch.index_count as usize)
        {
            step_edges.extend(indices.iter().map(|&index| (index, edge)));
        }
    }
    grouping::group_by_material(
        &mut mesh.indices,
        &mut mesh.batches,
        &mut switches,
        &mut blended,
        &mut mesh.plane_batches,
    );
    let clusters = grouping::cluster_by_cell(
        &mut mesh.indices,
        &mesh.batches,
        &mesh.vertices,
    );

    let water_sky_tops = deep_water
        .seen_sectors()
        .map(|seen| sky.and_then(|sky| sky.top(seen)))
        .collect();
    Ok(MapScene {
        vertices: mesh.vertices,
        indices: mesh.indices,
        materials: mesh.materials,
        batches: mesh.batches,
        clusters,
        animations,
        switches,
        blend_order: blend_order(map, blended),
        step_edges,
        plane_batches: mesh.plane_batches,
        plane_materials,
        scroll_entries,
        placed: traits.placed.clone(),
        deep_water,
        water_sky_tops,
        sector_colormaps: traits.sector_colormaps,
        diagnostics,
    })
}

/// [`sky_group_tops`], as sectors of the map whose ceiling is the same in every
/// view of deep water.
fn water_safe_sky_tops(
    deep_water: &DeepWater,
    sectors: &[MapSector],
    links: impl Iterator<Item = (usize, usize)>,
) -> Vec<Option<usize>> {
    let highest = |seen| deep_water.highest_ceiling(seen, sectors);
    let mut raised = sectors.to_vec();
    for (seen, sector) in raised.iter_mut().enumerate() {
        if let Some(top) = sectors.get(highest(seen)) {
            sector.ceiling_height = top.ceiling_height;
        }
    }
    let tops = sky_group_tops(&raised, links);
    tops.into_iter().map(|top| top.map(highest)).collect()
}

/// The entry of the scroll table for each surface that scrolls or has a
/// placement, in some view at least.
fn scroll_entries(
    scrolling: &BTreeSet<ScrollingSurface>,
    deep_water: &DeepWater,
) -> BTreeMap<ScrollingSurface, u32> {
    let seen = deep_water
        .scrolling(|surface| scrolling.contains(&surface))
        .map(ScrollingSurface::Plane);
    scrolling.iter().copied().chain(seen).zip(0..).collect()
}

/// Takes a texture name nothing defines for no texture, as Helion does. Maps
/// store other things there, such as the colors of some ports' line specials.
fn without_undefined_textures(
    side: MapSidedef,
    pictures: Pictures<'_>,
) -> MapSidedef {
    let defined = |name: Option<LumpName>| {
        name.filter(|&n| pictures.of_wall(n).is_some())
    };
    MapSidedef {
        upper: defined(side.upper),
        lower: defined(side.lower),
        middle: defined(side.middle),
        ..side
    }
}

/// Appends the walls of every linedef and returns the switch surfaces among
/// them, with their linedefs.
fn append_walls(
    map: &DecodedMap,
    inputs: &SceneInputs<'_>,
    rules: &TextureRules,
    traits: &SurfaceTraits,
    pieces: &HashMap<(usize, usize), Vec<SidePiece>>,
    mesh: &mut MeshBuffers,
) -> Result<Vec<(usize, PendingSwitch)>, SceneError> {
    let mut pending = Vec::new();
    let masked_steps = masked_order::masked_steps(map, inputs.vertices);
    let lines: Vec<_> = map.linedefs().collect();
    let faced = faced_sides(&lines, inputs.sidedefs, inputs.vertices);
    for ((index, linedef), [front_faced, back_faced]) in
        lines.into_iter().enumerate().zip(faced)
    {
        let (Some(start), Some(end)) = (
            inputs.vertices.get(linedef.start),
            inputs.vertices.get(linedef.end),
        ) else {
            continue;
        };
        let side = |sidedef: Option<usize>, side, faced| WallSide {
            scroll_entry: sidedef.and_then(|sidedef| {
                inputs.scroll_entry(ScrollingSurface::Side(sidedef))
            }),
            masked_steps: masked_steps
                .get(&(index, side))
                .copied()
                .unwrap_or(0),
            translucent: pieces
                .get(&(index, side))
                .map(Vec::as_slice)
                .unwrap_or_default(),
            mixing_table: traits.translucent.get(&index).copied().flatten(),
            faced,
        };
        let line = WallLine {
            index,
            linedef,
            ends: WallEnds { left: *start, right: *end },
            front: side(linedef.front, 0, front_faced),
            back: side(linedef.back, 1, back_faced),
        };
        let switch = append_line_walls(&line, &rules.switches, inputs, mesh)?;
        pending.extend(switch.map(|switch| (index, switch)));
    }
    Ok(pending)
}

/// Gives every switch surface a batch of its own.
fn isolate_switches(
    pending: &[(usize, PendingSwitch)],
    mesh: &mut MeshBuffers,
) -> Vec<SceneSwitch> {
    let ranges: Vec<_> = pending
        .iter()
        .map(|(_, switch)| (switch.first_index, QUAD_INDICES))
        .collect();
    // Isolating switches can split an earlier wall batch. Flood quads each
    // have a dedicated batch; their first indices survive the splits.
    let flood_ranges: Vec<_> = mesh
        .plane_batches
        .iter()
        .filter_map(|changing| {
            Some(mesh.batches.get(changing.batch)?.first_index)
        })
        .collect();
    let switches = isolate_batches(&mut mesh.batches, &ranges)
        .into_iter()
        .zip(pending)
        .filter_map(|(batch, (line, switch))| {
            Some(SceneSwitch {
                line: *line,
                batch: batch?,
                toggled_material: switch.toggled_material,
            })
        })
        .collect();
    for (changing, first_index) in
        mesh.plane_batches.iter_mut().zip(flood_ranges)
    {
        if let Ok(batch) = mesh
            .batches
            .binary_search_by_key(&first_index, |batch| batch.first_index)
        {
            changing.batch = batch;
        }
    }
    switches
}

/// Adds the materials a changing plane may take, by flat name. Transfers
/// copy original names of the same kind of plane, even through a chain of
/// sectors.
fn add_plane_materials(
    inputs: &SceneInputs<'_>,
    mesh: &mut MeshBuffers,
) -> HashMap<LumpName, usize> {
    let mut plane_materials = HashMap::new();
    if mesh.plane_batches.is_empty() {
        return plane_materials;
    }
    let changes = |kind| {
        mesh.plane_batches.iter().any(|changing| changing.plane.kind == kind)
    };
    // Deep water may show either flat on both sides of its surface.
    let swaps = inputs.deep_water.seen_sectors().next().is_some();
    let floors = swaps || changes(PlaneKind::Floor);
    let ceilings = swaps || changes(PlaneKind::Ceiling);
    let names = inputs.sectors.iter().flat_map(|sector| {
        [
            sector.floor_flat.filter(|_| floors),
            sector.ceiling_flat.filter(|_| ceilings),
        ]
    });
    for name in names.flatten() {
        let Some(material) = planes::changing_plane_material(
            name,
            inputs.sky,
            None,
            inputs.pictures,
        ) else {
            continue;
        };
        plane_materials
            .entry(name)
            .or_insert_with(|| mesh.material_index(material));
    }
    if let Some(sky) = inputs.sky {
        for (&name, &material) in &sky.mapped.flats {
            plane_materials.insert(name, mesh.material_index(material));
        }
    }
    plane_materials
}

const fn unlimited(plane: ScenePlane) -> VertexHeight {
    VertexHeight { plane, limit: HeightLimit::None }
}

fn finite_f32(field: &'static str, value: f64) -> Result<f32, SceneError> {
    let converted = value as f32;
    if converted.is_finite() {
        Ok(converted)
    } else {
        Err(SceneError::InvalidCoordinate { field, value })
    }
}

#[cfg(test)]
mod tests;
